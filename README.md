<img align="right" src="https://gabekutner.github.io/img/atlas-logo.svg" alt="Atlas Logo" width="200">

# Atlas: A Self-Hosted Map Engine for Live Tracking, Routing, and Search

[![test-linux](https://github.com/gabekutner/atlas/actions/workflows/test-linux.yml/badge.svg)](https://github.com/gabekutner/atlas/actions/workflows/test-linux.yml)
[![test-macos](https://github.com/gabekutner/atlas/actions/workflows/test-macos.yml/badge.svg)](https://github.com/gabekutner/atlas/actions/workflows/test-macos.yml)
[![test-windows](https://github.com/gabekutner/atlas/actions/workflows/test-windows.yml/badge.svg)](https://github.com/gabekutner/atlas/actions/workflows/test-windows.yml)
[![test-sdk](https://github.com/gabekutner/atlas/actions/workflows/test-sdk.yml/badge.svg)](https://github.com/gabekutner/atlas/actions/workflows/test-sdk.yml)
[![License](https://img.shields.io/badge/License-Apache%202.0-blue.svg)](LICENSE)

Atlas is a map engine you host yourself. It snaps live locations to roads, routes between places, works out travel times, and searches for places, all from OpenStreetMap data that it turns into compact files ahead of time and serves answers from.

It exists because map APIs from Google and Mapbox charge per request, their costs are hard to predict, and there's no way to cap them. An app that tracks moving devices or asks for for many travel times at once runs up that bill fast. Atlas runs on your own server instead, so the only cost is the machine.
