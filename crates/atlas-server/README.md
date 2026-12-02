The `atlas-server` crate serves live map matching. The backend that phones report to calls the `Tracking` service in `proto/atlas/v1/tracking.proto` over gRPC, bringing its key with every call.

* `Report` sends a location and gets back where the device is and, once settled, the road it's on. 
* `Forget` drops a device. 
* `Locate` gives a device's latest position.

Every device is kept in Redis between reports, so any number of copies of the server can share the work and a restart loses nothing. A device nobody has heard from for ten minutes is forgotten.

Viewers, such as a dashboard following a fleet, connect to `/subscribe` over a WebSocket. A viewer authorizes with a token signed with the server's secret that lists the devices it may watch and lasts no longer than an hour, subscribes to some of them, and gets each update as it happens, whichever copy of the server handled the report.

To run it, start Redis, then start the server with a tiles folder made by `atlas-builder`. From the root of the repository:

```
redis-server --daemonize yes
ATLAS_KEY=<key> ATLAS_WATCH_SECRET=<secret> cargo run --release -p atlas-server -- data/tiles
```

`ATLAS_KEY` is the key every gRPC call has to bring, in an `authorization` header as `Bearer <key>`. `ATLAS_WATCH_SECRET` is the secret that viewer tokens are signed with. Each needs at least 32 characters, and the server won't start without both. `openssl rand -hex 32` makes one.

The server answers gRPC on port 50051 and viewers on port 8080, and expects Redis on `localhost:6379`. To change these, set `ATLAS_ADDRESS`, `ATLAS_WATCH_ADDRESS` or `ATLAS_REDIS` the same way. `ATLAS_REDIS` also takes a full address, such as `rediss://:<password>@host:6379`, for a Redis that needs a password or an encrypted connection. `ATLAS_WATCH_LIMIT` sets how many viewers can be connected at once, which is 10000 unless set. For example:

```
ATLAS_KEY=<key> ATLAS_WATCH_SECRET=<secret> ATLAS_REDIS=localhost:6380 cargo run --release -p atlas-server -- data/tiles
```
