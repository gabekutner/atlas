The `atlas-server` crate serves live map matching. The backend that phones report to calls the `Tracking` service in `proto/atlas/v1/tracking.proto` over gRPC, bringing its key with every call.

* `Report` sends a location and gets back where the device is and, once settled, the road it's on. 
* `Forget` drops a device. 
* `Locate` gives a device's latest position.

Every device is kept in Redis between reports, so any number of copies of the server can share the work and a restart loses nothing. A device nobody has heard from for ten minutes is forgotten.

Viewers, such as a dashboard following a fleet, connect to `/subscribe` over a WebSocket. A viewer authorizes with a token signed with the server's secret that lists the devices it may watch and lasts no longer than an hour, subscribes to some of them, and gets each update as it happens, whichever copy of the server handled the report.

To run it, start Redis, then start the server with the tiles `atlas-builder` made. From the root of the repository:

```
redis-server --daemonize yes
ATLAS_KEY=<key> ATLAS_WATCH_SECRET=<secret> cargo run --release -p atlas-server -- data/tiles
```

`ATLAS_KEY` is the key every gRPC call has to bring, in an `authorization` header as `Bearer <key>`. `ATLAS_WATCH_SECRET` is the secret that viewer tokens are signed with. Each needs at least 32 characters, and the server won't start without both. `openssl rand -hex 32` makes one.

The tiles can also be named with `ATLAS_TILES` instead of on the command line.

The server answers gRPC on port 50051 and viewers on port 8080, and expects Redis on `localhost:6379`. To change these, set `ATLAS_ADDRESS`, `ATLAS_WATCH_ADDRESS` or `ATLAS_REDIS` the same way. `ATLAS_REDIS` also takes a full address, such as `rediss://:<password>@host:6379`, for a Redis that needs a password or an encrypted connection. For example:

The viewer port also answers `/health` with `ok`, for anything that needs to check the server is up.

```
ATLAS_KEY=<key> ATLAS_WATCH_SECRET=<secret> ATLAS_REDIS=localhost:6380 cargo run --release -p atlas-server -- data/tiles
```

### Tiles from a bucket

Instead of a folder, the server can be given a bucket the tiles were uploaded to:

```
ATLAS_BUCKET_ENDPOINT=https://<account>.r2.cloudflarestorage.com ATLAS_BUCKET_KEY=<id> ATLAS_BUCKET_SECRET=<secret> ATLAS_KEY=<key> ATLAS_WATCH_SECRET=<secret> cargo run --release -p atlas-server -- s3://<bucket>
```

It opens the newest build in the bucket when it starts. A tile is downloaded the first time a device is in it and kept in a cache folder, so the server only ever holds the parts of the map its devices are in. `ATLAS_CACHE` sets where the cache folder is, and `ATLAS_CACHE_LIMIT` how many megabytes it may grow to, which is 1024 unless set. `ATLAS_BUCKET_REGION` is `auto` unless set, which is what Cloudflare R2 wants.
