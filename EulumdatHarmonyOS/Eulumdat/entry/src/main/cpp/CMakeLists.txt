# The NAPI module of Candelabra's screens (libcandelabra_napi.so) over the
# Rust library's C surface (libcandelabra.so in entry/libs/<arch>, built by
# scripts/build-harmonyos.sh).
cmake_minimum_required(VERSION 3.5.0)
project(candelabra_napi)

set(CANDELABRA_LIBS_DIR ${CMAKE_CURRENT_SOURCE_DIR}/../../../libs/${OHOS_ARCH})

include_directories(${CMAKE_CURRENT_SOURCE_DIR})
link_directories(${CANDELABRA_LIBS_DIR})

add_library(candelabra_napi SHARED candelabra_napi.cpp)
target_compile_features(candelabra_napi PRIVATE cxx_std_17)
target_link_libraries(candelabra_napi PUBLIC libace_napi.z.so candelabra)
