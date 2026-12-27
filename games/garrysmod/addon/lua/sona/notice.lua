-- Tells how far the avatar is that the player waits for, where the game tells about everything else. The window does that itself.

local shown

hook.Add( "SonaChanged", "Sona.Notice", function()
	local job = Sona.Job
	local isWanted = job and Sona.IsAwaited( job.avatar ) and not IsValid( Sona.Window )
	if isWanted and Sona.IsBusy() then
		local text, done = Sona.Progress()
		if text then
			notification.AddProgress( "Sona", text, done )
			shown = job
		end
		return
	end
	if not shown then return end
	notification.Kill( "Sona" )
	if isWanted and shown == job then
		local avatar, failure = Sona.Find( job.avatar ), Sona.Failures[ job.avatar ]
		local text = string.format( language.GetPhrase( "sona.ready" ), avatar and avatar.name or "" )
		notification.AddLegacy( failure or text, failure and NOTIFY_ERROR or NOTIFY_GENERIC, 5 )
	end
	shown = nil
end )
