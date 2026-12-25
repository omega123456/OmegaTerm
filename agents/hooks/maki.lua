-- Added by omegaTerm, so that it can continue this conversation after a restart.
-- It runs: omegaterm report-conversation maki <conversation>
local PROGRAM = {{program}}

maki.api.create_autocmd("TurnStart", {
  callback = function(event)
    maki.fn.jobstart({ PROGRAM, "report-conversation", "maki", event.data.session_id }, {})
  end,
})
