cmake_minimum_required(VERSION 3.15)

project(MusicPlayerMod VERSION 1.0.0 LANGUAGES CXX)

find_package(BML CONFIG REQUIRED)

bml_add_mod(MusicPlayerMod src/MusicPlayerMod.cpp)
bml_install_mod(MusicPlayerMod)