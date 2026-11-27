#![windows_subsystem = "windows"]
#![feature(const_heap, read_array)]
use std::{
	error::Error,
	io::Read,
	net::TcpListener,
	path::PathBuf,
	sync::{Arc, atomic::Ordering},
	thread,
};

use kira::sound::static_sound::{StaticSoundData, StaticSoundHandle};
use portable_atomic::AtomicF64;
use sola_raylib::{
	drawing::{RaylibDraw, RaylibShaderModeExt},
	math::rrect,
	shaders::RaylibShader,
	texture::{RaylibTexture2D, Texture2D},
};

static RATE: AtomicF64 = AtomicF64::new(1.);

fn main() -> Result<(), Box<dyn Error>> {
	let Ok(listener) = TcpListener::bind("127.0.0.1:4736") else {
		return Ok(());
	};
	thread::spawn(move || {
		for stream in listener.incoming() {
			if let Ok(mut stream) = stream
				&& let Ok(bytes) = stream.read_array()
			{
				RATE.store(f64::from_le_bytes(bytes), Ordering::Release);
			}
		}
	});

	let mut app = MyApp::new(kira::AudioManager::<kira::DefaultBackend>::new(kira::AudioManagerSettings::default())?);

	let (mut rl, thread) = sola_raylib::init()
		.size(320, 240)
		.resizable()
		.title("Rust Music Player")
		.highdpi()
		.build();
	rl.set_target_fps(100);

	let mut egrl = egui_raylib::EguiRaylib::default();
	egrl.ctx().options_mut(|o| {
		o.theme_preference = egui::ThemePreference::Light;
		o.zoom_factor = 1.5;
		o.zoom_with_keyboard = false;
	});
	let mut defs = egui::FontDefinitions::empty();
	defs.families.insert(egui::FontFamily::Proportional, vec!["myfont".to_owned()]);
	defs.font_data.insert(
		"myfont".to_owned(),
		Arc::new(egui::FontData::from_static(include_bytes!("../SarasaUiSC-Regular.ttf"))),
	);
	egrl.ctx().set_fonts(defs);
	egrl.ctx().set_visuals_of(
		egui::Theme::Light,
		egui::Visuals {
			text_options: egui::epaint::TextOptions {
				color_transfer_function: egui::epaint::FontColorTransferFunction::Off,
				font_hinting: false,
				..Default::default()
			},
			slider_trailing_fill: true,
			handle_shape: egui::style::HandleShape::Circle,
			..egui::Visuals::light()
		},
	);
	egrl.ctx().set_visuals_of(
		egui::Theme::Dark,
		egui::Visuals {
			text_options: egui::epaint::TextOptions {
				color_transfer_function: egui::epaint::FontColorTransferFunction::Off,
				font_hinting: false,
				..Default::default()
			},
			slider_trailing_fill: true,
			handle_shape: egui::style::HandleShape::Circle,
			..egui::Visuals::dark()
		},
	);

	let mut the_shader = rl
		.load_shader_from_memory(
			&thread,
			None,
			Some(r"#version 330

in vec2 fragTexCoord;
in vec4 fragColor;

uniform sampler2D texture0;
uniform float percent;

out vec4 finalColor;

vec3 chrome(vec2 coord) {
	vec2 dir = coord - vec2(0.5);
	float dist = length(dir);
	vec2 offset = dir * dist * percent * 0.25;
	return vec3(texture(texture0, coord + offset).r, texture(texture0, coord).g, texture(texture0, coord - offset).b);
}

void main() {
	float strength = distance(fragTexCoord, vec2(0.5)) * distance(fragTexCoord, vec2(0.5)) * -percent;
	vec2 dir = normalize(fragTexCoord - vec2(0.5)) * strength;
	vec3 final = vec3(0);
	float SAMPLE_AMOUNT = 20;
	for (float i = 0; i < SAMPLE_AMOUNT; i++) {
		final += chrome(fragTexCoord + dir * (i / SAMPLE_AMOUNT)) / SAMPLE_AMOUNT;//texture(texture0, fragTexCoord + dir * (i / SAMPLE_AMOUNT)).rgb / SAMPLE_AMOUNT;
	}
	finalColor = vec4(final, 0.5);
}",
			),
		)
		.unwrap();
	let the_uniform_location = the_shader.get_shader_location("percent");

	let cow = std::borrow::Cow::Borrowed::<str>("双击列表项目播放");
	while !rl.window_should_close() {
		app.rate_cache.push(RATE.load(Ordering::Acquire));
		if let Some(x) = app.rate_cache.len().checked_sub(app.rate_cache_count) {
			app.rate_cache.drain(..x);
		}
		let avg_rate = app.calc_rate();

		if let Some(song) = &mut app.the_song {
			match song.handle.state() {
				kira::sound::PlaybackState::Playing => {
					app.song_pos = song.handle.position();
					song.handle.set_playback_rate(kira::Value::Fixed(kira::PlaybackRate(avg_rate)), TWEEN);
				}
				kira::sound::PlaybackState::Stopped => {
					let tmp = song.index_in_list;
					app.play_sound((tmp + 1) % app.song_list.len(), avg_rate);
				}
				_ => (),
			}
		}

		let mut will_change_bg = false;
		egrl.run(&mut rl, |ui| {
			ui.style_mut().spacing.item_spacing = egui::Vec2::ZERO;
			egui::Panel::bottom("bottom").frame(egui::Frame::NONE).resizable(false).show(ui, |ui| {
				let mut the_width = 0.;
				ui.horizontal(|ui| {
					egui::Popup::menu(&ui.button("设置"))
						.frame(egui::Frame::menu(ui.style()).inner_margin(4).corner_radius(11))
						.close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
						.show(|ui| {
							ui.style_mut().spacing.item_spacing = egui::Vec2::ZERO;
							if ui.button("更换背景图").clicked() {
								will_change_bg = true;
							}
							ui.checkbox(&mut app.sqrt_x, "先对x开平方根");
							ui.horizontal(|ui| {
								ui.label("音调=");
								ui.add(
									egui::widgets::DragValue::new(&mut app.rate_multiply)
										.range(0.0..=f64::INFINITY)
										.fixed_decimals(2)
										.speed(0.02),
								);
								ui.label("x+");
								ui.add(egui::widgets::DragValue::new(&mut app.rate_add).fixed_decimals(2).speed(0.02));
							});
							ui.horizontal(|ui| {
								ui.label("x缓存数量");
								egui::Frame::group(ui.style())
									.inner_margin(egui::Margin::ZERO)
									.corner_radius(7)
									.show(ui, |ui| {
										ui.horizontal(|ui| {
											ui.selectable_value(&mut app.rate_cache_count, 1, "1");
											ui.selectable_value(&mut app.rate_cache_count, 5, "5");
											ui.selectable_value(&mut app.rate_cache_count, 10, "10");
											ui.selectable_value(&mut app.rate_cache_count, 15, "15");
											ui.selectable_value(&mut app.rate_cache_count, 20, "20");
										});
									});
							});
							ui.horizontal(|ui| {
								ui.label("音量");
								if ui
									.add(
										egui::Slider::new(&mut app.volume, 0.001..=1.)
											.fixed_decimals(2)
											.step_by(0.01)
											.custom_formatter(|x, _| format!("{}%", (x * 100.99) as u8)),
									)
									.changed()
									&& let Some(song) = &mut app.the_song
								{
									song.handle.set_volume(kira::Value::Fixed(kira::Decibels(vol2db(app.volume))), TWEEN);
								}
							});
						});
					the_width = ui.available_width() - 64.;
					ui.with_layout(egui::Layout::left_to_right(egui::Align::Center).with_main_justify(true), |ui| {
						ui.label(if let Some(song) = &app.the_song { format!("正在播放：{}", song.name) } else { cow.to_string() })
					});
				});
				if let Some(song) = &mut app.the_song {
					ui.horizontal(|ui| {
						if song.handle.state() == kira::sound::PlaybackState::Playing {
							if ui.button("暂停").clicked() {
								song.handle.pause(TWEEN);
							}
						} else if song.handle.state() == kira::sound::PlaybackState::Paused {
							if ui.button("继续").clicked() {
								song.handle.resume(TWEEN);
							}
						}
						ui.spacing_mut().slider_width = the_width;
						if ui
							.add(
								egui::Slider::new(&mut app.song_pos, 0.0..=song.duration_secs)
									.smart_aim(false)
									.fixed_decimals(2)
									.step_by(0.01),
							)
							.dragged()
						{
							song.handle.seek_to(app.song_pos);
						}
					});
				}
			});
			egui::CentralPanel::no_frame().show(ui, |ui| {
				egui::Panel::bottom("bottom4")
					.frame(egui::Frame::NONE)
					.resizable(false)
					.show_separator_line(false)
					.show(ui, |ui| {
						ui.columns_const(|[c1, c2, c3, c4]| {
							if c1.button("添加").clicked() {
								if let Some(files) = rfd::FileDialog::new()
									.set_title("添加")
									.add_filter("音频", &["mp3", "ogg", "wav", "flac", "m4a"])
									.pick_files()
								{
									app.song_list.extend(
										files
											.into_iter()
											.map(|f| (f.file_name().unwrap_or_default().to_string_lossy().into_owned(), f)),
									);
								}
							}
							c2.add_enabled_ui(app.select_index != 0 && app.select_index < app.song_list.len(), |ui| {
								if ui.button("↑").clicked() {
									if let Some(song) = &mut app.the_song {
										if song.index_in_list == app.select_index - 1 {
											song.index_in_list = app.select_index;
										} else if song.index_in_list == app.select_index {
											song.index_in_list = app.select_index - 1;
										}
									}
									app.song_list.swap(app.select_index - 1, app.select_index);
									app.select_index -= 1;
								}
							});
							c3.add_enabled_ui(app.song_list.len() != 0 && app.select_index < app.song_list.len() - 1, |ui| {
								if ui.button("↓").clicked() {
									if let Some(song) = &mut app.the_song {
										if song.index_in_list == app.select_index {
											song.index_in_list = app.select_index + 1;
										} else if song.index_in_list == app.select_index + 1 {
											song.index_in_list = app.select_index;
										}
									}
									app.song_list.swap(app.select_index, app.select_index + 1);
									app.select_index += 1;
								}
							});
							c4.add_enabled_ui(app.song_list.len() != 0 && app.select_index < app.song_list.len(), |ui| {
								if ui.button("移除").clicked() {
									if let Some(mut song) = app.the_song.take_if(|s| s.index_in_list == app.select_index) {
										song.handle.stop(TWEEN);
									}
									if let Some(song) = &mut app.the_song
										&& song.index_in_list > app.select_index
									{
										song.index_in_list -= 1;
									}
									app.song_list.remove(app.select_index);
								}
							});
						});
					});
				let height = ui.available_height();
				egui_extras::TableBuilder::new(ui)
					.striped(true)
					.min_scrolled_height(0.)
					.max_scroll_height(height)
					.sense(egui::Sense::click())
					.cell_layout(egui::Layout::left_to_right(egui::Align::Center))
					.column(egui_extras::Column::remainder())
					.body(|body| {
						body.rows(16., app.song_list.len(), |mut row| {
							let row_index = row.index();
							row.set_selected(app.select_index == row_index);
							row.col(|ui| {
								ui.add(egui::Label::new(&app.song_list[row_index].0).selectable(false));
							});
							if row.response().clicked() {
								app.select_index = row_index;
							}
							if row.response().double_clicked() {
								app.play_sound(row_index, avg_rate);
							}
						});
					});
			});
		});
		if will_change_bg && let Some(file) = rfd::FileDialog::new().set_title("更换背景图").add_filter("图片", &["png"]).pick_file() {
			if let Ok(tex) = rl.load_texture(&thread, &file.to_string_lossy()) {
				tex.set_texture_filter(&thread, sola_raylib::ffi::TextureFilter::TEXTURE_FILTER_BILINEAR);
				tex.set_texture_wrap(&thread, sola_raylib::ffi::TextureWrap::TEXTURE_WRAP_CLAMP);
				app.background = Some(tex);
			} else {
				rfd::MessageDialog::new()
					.set_title("错误")
					.set_description("加载图片失败！")
					.set_level(rfd::MessageLevel::Error)
					.show();
			}
		}

		let mut d = rl.begin_drawing(&thread);
		{
			let (r, g, b, a) = egrl.ctx().global_style().visuals.panel_fill.to_tuple();
			d.clear_background(sola_raylib::color::rcolor(r, g, b, a));
		}
		if let Some(bg) = &app.background {
			the_shader.set_shader_value(the_uniform_location, (avg_rate as f32 - 0.1) / 9.9);
			d.draw_shader_mode(&mut the_shader, |mut s| {
				s.draw_texture_pro(
					bg,
					rrect(0., 0., bg.width, bg.height),
					rrect(0., 0., s.get_screen_width(), s.get_screen_height()),
					sola_raylib::math::Vector2::zero(),
					0.,
					sola_raylib::color::Color::WHITE,
				);
			});
		}
		egrl.draw(&mut d, &thread)?;
	}
	Ok(())
}

struct MyApp {
	player: kira::AudioManager,
	the_song: Option<SongInfo>,
	song_pos: f64,
	volume: f32,
	song_list: Vec<(String, PathBuf)>,
	select_index: usize,
	background: Option<Texture2D>,
	rate_multiply: f64,
	rate_add: f64,
	rate_cache_count: usize,
	rate_cache: Vec<f64>,
	sqrt_x: bool,
}

impl MyApp {
	const fn new(player: kira::AudioManager) -> Self {
		Self {
			player,
			the_song: None,
			song_pos: 0.,
			volume: 1.,
			song_list: vec![],
			select_index: 0,
			background: None,
			rate_multiply: 1.,
			rate_add: 0.,
			rate_cache_count: 1,
			rate_cache: Vec::with_capacity(21),
			sqrt_x: false,
		}
	}
}

impl MyApp {
	fn play_sound(&mut self, index: usize, rate: f64) {
		if let Ok(data) = StaticSoundData::from_file(&self.song_list[index].1) {
			let duration_secs = data.unsliced_duration().as_secs_f64();
			if let Ok(mut new_song) = self.player.play(data) {
				if let Some(mut old_song) = self.the_song.take() {
					old_song.handle.stop(TWEEN);
				}
				new_song.set_volume(kira::Value::Fixed(kira::Decibels(vol2db(self.volume))), TWEEN);
				new_song.set_playback_rate(kira::Value::Fixed(kira::PlaybackRate(rate)), TWEEN);
				self.the_song = Some(SongInfo {
					handle: new_song,
					name: self.song_list[index].0.clone(),
					index_in_list: index,
					duration_secs,
				});
			}
		} else {
			rfd::MessageDialog::new()
				.set_title("错误")
				.set_description(format!("无法播放：{}！", self.song_list[index].1.to_string_lossy()))
				.set_level(rfd::MessageLevel::Error)
				.show();
		}
	}

	#[inline(always)]
	fn calc_rate(&self) -> f64 {
		let x = self.rate_cache.iter().sum::<f64>() / self.rate_cache.len() as f64;
		(if self.sqrt_x { x.sqrt() } else { x } * self.rate_multiply + self.rate_add).clamp(0.1, 10.)
	}
}

#[inline(always)]
fn vol2db(vol: f32) -> f32 {
	vol.log10() * 20.
}

struct SongInfo {
	handle: StaticSoundHandle,
	name: String,
	index_in_list: usize,
	duration_secs: f64,
}

const TWEEN: kira::Tween = kira::Tween {
	start_time: kira::StartTime::Immediate,
	duration: core::time::Duration::ZERO,
	easing: kira::Easing::Linear,
};
