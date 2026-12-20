-- Dónde está tigrito.exe (o la app en Mac).
local LrPathUtils = import "LrPathUtils"
local LrFileUtils = import "LrFileUtils"
local LrPrefs = import "LrPrefs"

local Ruta = {}

local function limpiar(texto)
	if not texto then return nil end
	texto = texto:gsub("^\239\187\191", "") -- marca de orden de bytes (UTF-8)
	texto = texto:gsub("^%s+", ""):gsub("%s+$", "")
	if texto == "" then return nil end
	return texto
end

local function existe(ruta)
	return ruta and LrFileUtils.exists(ruta) == "file"
end

--- Ruta elegida a mano en el Administrador de plugins, la que dejó el
--- instalador (ruta.txt) o las ubicaciones habituales.
function Ruta.buscar()
	local candidatas = {}
	-- Sin huecos: ipairs se detendría en el primer nil.
	local function agregar(ruta)
		if ruta then table.insert(candidatas, ruta) end
	end
	local prefs = LrPrefs.prefsForPlugin()
	agregar(limpiar(prefs.ruta))
	agregar(limpiar(LrFileUtils.readFile(LrPathUtils.child(_PLUGIN.path, "ruta.txt"))))
	-- Lightroom no deja usar os.getenv: la carpeta personal se pide a Lightroom.
	local casa = LrPathUtils.getStandardFilePath("home")
	if WIN_ENV then
		if casa then
			agregar(LrPathUtils.child(casa, "AppData\\Local\\Programs\\Tigrito\\tigrito.exe"))
		end
		agregar("C:\\Program Files\\Tigrito\\tigrito.exe")
	else
		agregar("/Applications/Tigrito.app/Contents/MacOS/tigrito")
		if casa then
			agregar(LrPathUtils.child(casa, "Applications/Tigrito.app/Contents/MacOS/tigrito"))
		end
	end
	for _, ruta in ipairs(candidatas) do
		if existe(ruta) then return ruta end
	end
	return nil
end

return Ruta
