function omegaterm_tell
    read --local secret <$omegaterm_folder/secret
    set -l values (string escape --style=url -- $argv)
    builtin printf '\e]9278;%s;%s\a' $secret (string join ';' -- $values)
end

function omegaterm_command_starts --on-event fish_preexec
    omegaterm_tell command $argv
end

function omegaterm_command_ends --on-event fish_postexec
    omegaterm_tell command-ended
end
