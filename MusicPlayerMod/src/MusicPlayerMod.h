#pragma once
#include <optional>
#include <BML/IMod.h>
#include <WinSock2.h>

union DoubleBytes {
	double d;
	char bytes[sizeof(double)];
};

class MusicPlayerMod final : public IMod {
public:
	explicit MusicPlayerMod(IBML* bml) : IMod(bml) {}

	const char* GetID() override { return "badlaughcat.musicplayer"; }
	const char* GetVersion() override { return "1.0.0"; }
	const char* GetName() override { return "Music Player"; }
	const char* GetAuthor() override { return "一只逗比坏笑喵"; }
	const char* GetDescription() override { return "音乐能跟随小球速度变调的音乐播放器"; }
	DECLARE_BML_VERSION;

	void OnLoad() override;
	void OnUnload() override;
	void OnProcess() override;
	void TryConnect();
	void Disconnect();

private:
	std::optional<SOCKET> theSocket;
	sockaddr_in theAddr;
	VxVector lastPos;
	DoubleBytes iShowSpeed;
};

class TheCommand final : public ICommand {
public:
	explicit TheCommand(MusicPlayerMod* mm) : theMod(mm) {}

	std::string GetName() override { return "musicplayer"; }
	std::string GetAlias() override { return ""; }
	std::string GetDescription() override { return "Connect or disconnect to the music player"; }
	bool IsCheat() override { return false; }

	void Execute(IBML*, const std::vector<std::string>& args) override {
		if (args.size() != 2) return;
		if (args[1] == "connect")
			theMod->TryConnect();
		else if (args[1] == "disconnect")
			theMod->Disconnect();
	}

	const std::vector<std::string> GetTabCompletion(IBML*, const std::vector<std::string>& args) override {
		return args.size() == 2 ? std::vector<std::string>{"connect", "disconnect"} : std::vector<std::string>{};
	}

private:
	MusicPlayerMod* theMod;
};