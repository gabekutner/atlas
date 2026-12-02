The `example` folder runs Atlas end to end on your own computer. A small backend plays recorded drives through San Francisco into `atlas-server` as if a phone were sending its GPS, and a mobile app watches the car move along the road with the `@gabekutner/react-native-atlas` SDK.

The `backend` folder is what your own backend would do. `atlas.ts` reports a device's locations to `atlas-server` with the server's key, and `token.ts` signs the tokens that let an app watch a device. The rest of it only plays the drives in `trips`.

The `mobileapp` folder is an Expo app with a full screen map. Its settings page picks a drive to play and turns each thing drawn on the map on and off: 
* The marker the SDK draws
* The locations the phone reported in red 
* The locations the server snapped to the road in purple 
* And where the car really was in yellow

### Running the example

1. Build tiles for San Francisco with [`atlas-builder`](../crates/atlas-builder), upload them to your bucket with [`atlas-upload`](../crates/atlas-upload), and fill in `.env` at the root of the repository from `.env.example`.

2. From this folder, start the server, Redis and the backend:

```bash
docker compose up --build
```

3. Build the SDK, which the mobile app loads from the `sdk` folder:

```bash
(cd ../sdk && npm install && npm run build)
```

4. From `mobileapp`, install and start the app. It's an Expo app that uses a development build, so run it the way [Expo's docs](https://expo.dev/) describe.

```bash
npm install
npm start
```

5. Open the app's settings, open Trip and pick a drive. The car appears a few seconds later. 

The phone has to be on the same network as the computer, since the app reaches the server and the backend at the address it was loaded from.
