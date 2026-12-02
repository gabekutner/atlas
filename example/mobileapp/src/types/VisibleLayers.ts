import type CONST from "@src/CONST";

type LayerName = (typeof CONST.LAYERS)[keyof typeof CONST.LAYERS];

/** Whether each layer is drawn on the map */
type VisibleLayers = Record<LayerName, boolean>;

export type {LayerName};
export default VisibleLayers;
