<img align="right" src="https://gabekutner.github.io/img/atlas-logo.svg" alt="Atlas Logo" width="200">

# Atlas: A Self-Hosted Map Engine for Live Map Matching

[![test-linux](https://github.com/gabekutner/atlas/actions/workflows/test-linux.yml/badge.svg)](https://github.com/gabekutner/atlas/actions/workflows/test-linux.yml)
[![test-macos](https://github.com/gabekutner/atlas/actions/workflows/test-macos.yml/badge.svg)](https://github.com/gabekutner/atlas/actions/workflows/test-macos.yml)
[![test-windows](https://github.com/gabekutner/atlas/actions/workflows/test-windows.yml/badge.svg)](https://github.com/gabekutner/atlas/actions/workflows/test-windows.yml)
[![test-sdk](https://github.com/gabekutner/atlas/actions/workflows/test-sdk.yml/badge.svg)](https://github.com/gabekutner/atlas/actions/workflows/test-sdk.yml)
[![License](https://img.shields.io/badge/License-Apache%202.0-blue.svg)](LICENSE)

Atlas is a map engine you host yourself. It takes any stream of live locations, cleans and smooths it, snaps it to roads, and shows it as a marker moving smoothly on a map. Everything comes from OpenStreetMap data that it turns into compact files ahead of time.

It exists because there is nothing to install that does this. Mapbox will match a phone's own location on that phone and charge per user, but an app that shows somebody else's location on a map has to build the matching itself. Atlas is built to fill this exact gap, and it runs on your own server so the only cost is hosting.

## Deploying and Hosting

The server snaps locations to a road network, so it needs road data. That comes from an OpenStreetMap file (`.osm.pbf`), which the `atlas-builder` crate turns into tiles (small files the server can search quickly). Download `atlas-builder` and `atlas-upload` from the [latest release](https://github.com/gabekutner/atlas/releases/latest), then download a file for the area you want and build it. This does both for San Francisco on Linux.

```bash
curl -L https://github.com/gabekutner/atlas/releases/latest/download/atlas-linux-x86_64.tar.gz | tar -xz
curl -L -o SanFrancisco.osm.pbf https://download.bbbike.org/osm/bbbike/SanFrancisco/SanFrancisco.osm.pbf
./atlas-builder SanFrancisco.osm.pbf tiles
```

Tiles can get big, so they don't ship with the server. You'll need object storage that speaks S3 (like Cloudflare R2) to hold them, and the server pulls down only the ones it needs. Create a private bucket and an access key for it.

Everything from here on is set up in one file. Copy `.env.example` to `.env` and fill it in.

| Setting | What goes in it |
| --- | --- |
| `ATLAS_TILES` | `s3://<bucket>` |
| `ATLAS_BUCKET_ENDPOINT` | The bucket's address, such as `https://<account>.r2.cloudflarestorage.com` |
| `ATLAS_BUCKET_KEY` | The access key |
| `ATLAS_BUCKET_SECRET` | The secret of that access key |
| `ATLAS_KEY` | The key your backend sends with every location. `openssl rand -hex 32` makes one |
| `ATLAS_WATCH_SECRET` | The secret your backend signs viewer tokens with. Run `openssl rand -hex 32` again |

Load those settings into your terminal and upload the tiles.

```bash
set -a && source .env && set +a
./atlas-upload tiles s3://<bucket>
```

Then start the server. This runs it next to Redis, which it keeps each device's state in.

```bash
docker compose up -d
curl localhost:8080/health
```

The server listens on two ports and encrypts neither of them itself. Port `8080` is the one the SDK connects to, so put a proxy that handles encryption in front of it and point your domain at the proxy. Port `50051` takes locations from your own backend. The compose file only opens it to the machine it runs on, so keep it off the internet.

From there, your backend reports locations and signs viewer tokens, and your app draws them with the SDK. The [`example`](example) folder does all three on your own computer, and it's `backend` folder has the two files to to copy.

When map data changes, build and upload again and restart the server with `docker compose restart atlas`. There's more on that in [updating the tiles](crates/atlas-upload#updating-the-tiles).
