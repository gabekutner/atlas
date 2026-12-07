<onimg align="right" src="https://gabekutner.github.io/img/atlas-logo.svg" alt="Atlas Logo" width="200">

# Atlas: A Self-Hosted Map Engine for Live Map Matching

[![test-linux](https://github.com/gabekutner/atlas/actions/workflows/test-linux.yml/badge.svg)](https://github.com/gabekutner/atlas/actions/workflows/test-linux.yml)
[![test-macos](https://github.com/gabekutner/atlas/actions/workflows/test-macos.yml/badge.svg)](https://github.com/gabekutner/atlas/actions/workflows/test-macos.yml)
[![test-windows](https://github.com/gabekutner/atlas/actions/workflows/test-windows.yml/badge.svg)](https://github.com/gabekutner/atlas/actions/workflows/test-windows.yml)
[![test-sdk](https://github.com/gabekutner/atlas/actions/workflows/test-sdk.yml/badge.svg)](https://github.com/gabekutner/atlas/actions/workflows/test-sdk.yml)
[![License](https://img.shields.io/badge/License-Apache%202.0-blue.svg)](LICENSE)

Atlas is a map engine you host yourself. It takes any stream of live locations, cleans and smooths it, snaps it to roads, and shows it as a marker moving smoothly on a map. Everything comes from OpenStreetMap data that it turns into compact files ahead of time.

It exists because there is nothing to install that does this. Mapbox will match a phone's own location on that phone and charge per user, but an app that shows somebody else's location on a map has to build the matching itself. Atlas is built to fill this exact gap, and it runs on your own server so the only cost is hosting.
