# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
cmake_minimum_required(VERSION 3.16)
project(fcitx5-envi LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(Fcitx5Core REQUIRED)
find_package(PkgConfig REQUIRED)

add_library(envi MODULE envi_fcitx5.cpp)
set_target_properties(envi PROPERTIES PREFIX "")
target_link_libraries(envi PRIVATE Fcitx5::Core)

install(TARGETS envi DESTINATION "${FCITX_INSTALL_ADDONDIR}")
install(FILES envi-addon.conf RENAME envi.conf DESTINATION "${FCITX_INSTALL_PKGDATADIR}/addon")
install(FILES envi.conf DESTINATION "${FCITX_INSTALL_PKGDATADIR}/inputmethod")
