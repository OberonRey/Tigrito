--[[ Tigrito para Lightroom Classic.
Agrega una acción de posprocesamiento a la ventana Exportar: después de que
Lightroom guarda cada foto, Tigrito le quita la marca de IA (C2PA y
DigitalSourceType) sin recomprimirla.
https://github.com/OberonRey/Tigrito ]]

return {
	LrSdkVersion = 10.0,
	LrSdkMinimumVersion = 6.0,
	LrToolkitIdentifier = "io.github.oberonrey.tigrito",
	LrPluginName = LOC "$$$/Tigrito/Nombre=Tigrito",
	LrPluginInfoUrl = "https://oberonrey.github.io/Tigrito/",
	LrPluginInfoProvider = "TigritoInfo.lua",
	LrExportFilterProvider = {
		title = LOC "$$$/Tigrito/Filtro=Remove the AI mark (Tigrito)",
		file = "TigritoFiltro.lua",
		id = "tigrito",
	},
	VERSION = { major = 0, minor = 8, revision = 0, build = 0 },
}
