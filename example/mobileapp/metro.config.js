const path = require("path");
const {getDefaultConfig} = require("expo/metro-config");

const sdk = path.resolve(__dirname, "../../sdk");
const config = getDefaultConfig(__dirname);

config.watchFolders = [sdk];
config.resolver.nodeModulesPaths = [path.resolve(__dirname, "node_modules")];
config.resolver.blockList = [new RegExp(`^${escaped(path.join(sdk, "node_modules"))}/.*`)];

function escaped(text) {
	return text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

module.exports = config;
