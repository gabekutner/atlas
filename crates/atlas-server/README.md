The `atlas-server` crate serves live map matching. Phones, or the backend they report to, call the `Tracking` service in `proto/atlas/v1/tracking.proto` over gRPC. 

* `Report` sends a location and gets back where the device is and, once settled, the road it's on. 
* `Forget` drops a device. 
* `Locate` gives a device's latest position.

Every device is kept in Redis between reports, so any number of copies of the server can share the work and a restart loses nothing. A device nobody has heard from for ten minutes is forgotten.

Viewers, such as a dashboard following a fleet, connect to `/subscribe` over a WebSocket. A viewer authorizes with a token signed with the server's secret that lists the devices it may watch, subscribes to some of them, and gets each update as it happens, whichever copy of the server handled the report.

To run it, start Redis, then start the server with a tiles folder made by `atlas-builder`. From the root of the repository:

```
redis-server --daemonize yes
ATLAS_WATCH_SECRET=change-me cargo run --release -p atlas-server -- data/tiles
```

`ATLAS_WATCH_SECRET` is the secret that viewer tokens are signed with, and the server won't start without it. The server answers gRPC on port 50051 and viewers on port 8080, and expects Redis on `localhost:6379`. To change these, set `ATLAS_ADDRESS`, `ATLAS_WATCH_ADDRESS` or `ATLAS_REDIS` the same way as the secret, for example:

```
ATLAS_WATCH_SECRET=change-me ATLAS_REDIS=localhost:6380 cargo run --release -p atlas-server -- data/tiles
```
