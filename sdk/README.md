The `@gabekutner/react-native-atlas` package draws devices tracked by `atlas-server` on a map in a React Native app. It connects to the server's watch WebSocket, receives each device's matched positions as they happen, and turns them into a marker that glides along the road every frame, a few seconds behind live so the next update is nearly always in before it's needed.

Everything goes through one object, `ReactNativeAtlas`. Add listeners with its `on...` methods, call `ready` once when the app launches, then `connect`, and `watch` the devices to draw. Each `on...` method returns a subscription to `remove` when the listener is no longer needed.

```tsx
import ReactNativeAtlas from "@gabekutner/react-native-atlas";

useEffect(() => {
	const subscriptions = [ReactNativeAtlas.onMarkerFrame(handleMarkerFrame), ReactNativeAtlas.onAuthorization(handleAuthorization)];
	ReactNativeAtlas.ready({url: "wss://maps.yourapp.com/subscribe", authorization: {fetchAuthorizationToken}})
		.then(ReactNativeAtlas.connect);

	return () => subscriptions.forEach((subscription) => subscription.remove());
}, []);
```

The server only streams a device to a viewer holding a token, signed by your backend with the server's watch secret, that lists the device. `fetchAuthorizationToken` asks your backend for one. The SDK calls it when it connects, again before the token runs out, and again when the server refuses a device the token doesn't list, and `onAuthorization` reports each time it succeeds or fails.

In components, the `useMarker` and `useMarkers` hooks watch devices while they're mounted and give where to draw each one every frame, and `useConnectionState` follows the connection.

The [`example`](../example) folder at the root of the repository holds an Expo app and a small backend that can draw a replayed drive.
