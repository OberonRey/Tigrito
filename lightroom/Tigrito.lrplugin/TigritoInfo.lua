-- Sección en Archivo > Administrador de plugins: elegir dónde está Tigrito
-- (útil con la versión portable).
local LrView = import "LrView"
local LrDialogs = import "LrDialogs"
local LrPrefs = import "LrPrefs"
local Ruta = require "TigritoRuta"

local Info = {}

function Info.sectionsForTopOfDialog(f, propertyTable)
	local prefs = LrPrefs.prefsForPlugin()
	propertyTable.tigrito_ruta = Ruta.buscar() or ""
	return {
		{
			title = LOC "$$$/Tigrito/Nombre=Tigrito",
			bind_to_object = propertyTable,
			f:row {
				f:static_text { title = LOC "$$$/Tigrito/Ayuda=In the Export window, under Post-Process Actions, add “Remove the AI mark (Tigrito)”." , fill_horizontal = 1, height_in_lines = 2, width_in_chars = 60 },
			},
			f:row {
				f:static_text { title = LOC "$$$/Tigrito/Programa=Program:" },
				f:edit_field { value = LrView.bind "tigrito_ruta", fill_horizontal = 1, width_in_chars = 40, enabled = false },
				f:push_button {
					title = LOC "$$$/Tigrito/Elegir=Choose…",
					action = function()
						local elegido = LrDialogs.runOpenPanel {
							title = LOC "$$$/Tigrito/ElegirTitulo=Where is Tigrito?",
							canChooseFiles = true,
							canChooseDirectories = false,
							allowsMultipleSelection = false,
						}
						if elegido and elegido[1] then
							local ruta = elegido[1]
							if MAC_ENV and ruta:match("%.app$") then
								ruta = ruta .. "/Contents/MacOS/tigrito"
							end
							prefs.ruta = ruta
							propertyTable.tigrito_ruta = ruta
						end
					end,
				},
			},
		},
	}
end

return Info
