-- Acción de posprocesamiento de la ventana Exportar.
local LrView = import "LrView"
local LrTasks = import "LrTasks"
local LrPathUtils = import "LrPathUtils"
local LrFileUtils = import "LrFileUtils"
local Ruta = require "TigritoRuta"

local bind = LrView.bind

local Filtro = {}

Filtro.exportPresetFields = {
	{ key = "tigrito_nivel", default = 0 },
}

function Filtro.sectionForFilterInDialog(f, propertyTable)
	local exe = Ruta.buscar()
	local estado
	if exe then
		estado = LOC "$$$/Tigrito/Listo=Tigrito will clean each photo right after Lightroom saves it, without recompressing it."
	else
		estado = LOC "$$$/Tigrito/NoEncontrado=Tigrito was not found. Install it, or choose tigrito.exe in File > Plug-in Manager > Tigrito."
	end
	return {
		title = LOC "$$$/Tigrito/Titulo=Tigrito: remove the AI mark",
		f:row {
			f:static_text { title = LOC "$$$/Tigrito/Quitar=Remove:", alignment = "right", width = LrView.share "tigrito_etiqueta" },
			f:popup_menu {
				value = bind "tigrito_nivel",
				items = {
					{ title = LOC "$$$/Tigrito/Nivel0=Only the AI mark", value = 0 },
					{ title = LOC "$$$/Tigrito/Nivel1=AI mark and private data (GPS, serial numbers, author)", value = 1 },
					{ title = LOC "$$$/Tigrito/Nivel2=Deep clean (all metadata; keeps color profile and orientation)", value = 2 },
				},
			},
		},
		f:row {
			f:spacer { width = LrView.share "tigrito_etiqueta" },
			f:static_text { title = estado, fill_horizontal = 1, height_in_lines = 2, width_in_chars = 50 },
		},
	}
end

--- Ejecuta Tigrito sobre un archivo. Devuelve nil si salió bien, o el mensaje de error.
local function limpiar(exe, nivel, ruta)
	local salida = LrFileUtils.chooseUniqueFileName(
		LrPathUtils.child(LrPathUtils.getStandardFilePath("temp"), "tigrito-lightroom.txt"))
	local orden = string.format('"%s" --limpiar --nivel %d --reemplazar "%s" > "%s" 2>&1', exe, nivel, ruta, salida)
	if WIN_ENV then
		-- cmd.exe quita las comillas exteriores: se envuelve todo una vez más.
		orden = '"' .. orden .. '"'
	end
	local codigo = LrTasks.execute(orden)
	local texto = LrFileUtils.readFile(salida) or ""
	LrFileUtils.delete(salida)
	if codigo == 0 then return nil end
	texto = texto:gsub("%s+$", "")
	if texto == "" then texto = tostring(codigo) end
	return "Tigrito: " .. texto
end

function Filtro.postProcessRenderedPhotos(functionContext, filterContext)
	local exe = Ruta.buscar()
	local nivel = tonumber(filterContext.propertyTable.tigrito_nivel) or 0
	for sourceRendition, renditionToSatisfy in filterContext:renditions() do
		local ok, rutaOMensaje = sourceRendition:waitForRender()
		if ok then
			local fallo
			if exe then
				fallo = limpiar(exe, nivel, rutaOMensaje)
			else
				fallo = LOC "$$$/Tigrito/NoEncontrado=Tigrito was not found. Install it, or choose tigrito.exe in File > Plug-in Manager > Tigrito."
			end
			if fallo then
				renditionToSatisfy:renditionIsDone(false, fallo)
			end
		end
	end
end

return Filtro
