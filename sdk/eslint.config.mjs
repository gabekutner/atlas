import js from "@eslint/js";
import stylistic from "@stylistic/eslint-plugin";
import tseslint from "typescript-eslint";

export default tseslint.config(
	{ignores: ["dist", "example"]},
	js.configs.recommended,
	tseslint.configs.recommended,
	{
		plugins: {
			"@stylistic": stylistic
		},
		rules: {
			"@stylistic/indent": ["error", "tab"],
			"@stylistic/no-mixed-spaces-and-tabs": "error",
			"@stylistic/no-trailing-spaces": "error",
			"@stylistic/semi": ["error", "always"],
			"@stylistic/quotes": ["error", "double", {avoidEscape: true}],
			"@stylistic/object-curly-spacing": ["error", "never"]
		},
	}
);
