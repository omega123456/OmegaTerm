function omegaterm_tell
    set --local fish_trace
    set --local secret_file $omegaterm_folder/secret
    builtin test -r $secret_file; or return
    read --local secret <$secret_file
    set -l values (string escape --style=url -- $argv)
    builtin printf '\e]9278;%s;%s\a' $secret (string join ';' -- $values)
end

function omegaterm_announce_first_prompt --on-event fish_prompt
    functions --erase omegaterm_announce_first_prompt
    omegaterm_tell first-prompt
end

function omegaterm_command_starts --on-event fish_preexec
    omegaterm_tell command $argv
end

function omegaterm_command_ends --on-event fish_postexec
    omegaterm_tell command-ended
end
