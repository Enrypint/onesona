-- Keeps the engine in step with the game.
-- Without ZombieBuddy's part outside of the Workshop, none of the mod's Java functions exist.

if sonaTick then
	Events.OnTickEvenPaused.Add(function() sonaTick() end)
	Events.OnPreUIDraw.Add(function() sonaDoll() end)
	Events.OnMainMenuEnter.Add(function() sonaLeave() end)
end
