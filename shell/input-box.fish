set -g omegaterm_secret $OMEGATERM_SECRET
set -g omegaterm_folder $OMEGATERM_FOLDER
set -g omegaterm_own_bindings $OMEGATERM_INPUT_FISH
set -g omegaterm_draws_list $OMEGATERM_DRAWS_LIST
set -g omegaterm_history_elsewhere $OMEGATERM_HISTORY_ELSEWHERE
set -g omegaterm_prompt ''
set -g omegaterm_list_text ''
set -g omegaterm_added_names
set -g fish_greeting
set -e OMEGATERM_SECRET OMEGATERM_FOLDER OMEGATERM_INPUT_FISH OMEGATERM_DRAWS_LIST OMEGATERM_HISTORY_ELSEWHERE

function omegaterm_is_elsewhere
    test -n "$omegaterm_history_elsewhere"
end

if omegaterm_is_elsewhere
    set -l empty_folder $PWD
    set -g fish_history $omegaterm_history_elsewhere
    set -gx PATH $empty_folder
end

function fish_prompt
    omegaterm_tell prompt_started
    printf %s $omegaterm_prompt
    omegaterm_tell prompt_ended
    echo
end

function fish_title
end

function omegaterm_tell
    set -l values (string escape --style=url -- $argv)
    printf '\e]9278;%s;%s\a' $omegaterm_secret (string join ';' -- $values)
end

function omegaterm_typed_text
    commandline | string collect
end

function omegaterm_submit
    set -l text (omegaterm_typed_text)
    if commandline --paging-mode; and test "$text" != "$omegaterm_list_text"
        commandline -f execute
        return
    end
    omegaterm_tell submit "$text"
    commandline ''
    commandline -f repaint
end

function omegaterm_leave
    set -l text (omegaterm_typed_text)
    if test -n "$text"
        commandline -f delete-char
        return
    end
    omegaterm_tell submit exit
end

function omegaterm_before_list
    commandline --paging-mode
    set -g omegaterm_list_was_open $status
end

function omegaterm_after_list
    test $omegaterm_list_was_open -eq 0
    or set -g omegaterm_list_text (omegaterm_typed_text)
end

function omegaterm_forget_list
    set -g omegaterm_list_text ''
end

function omegaterm_ask_for_completions
    omegaterm_tell complete (commandline -C) (omegaterm_typed_text)
end

function omegaterm_clear
    omegaterm_tell clear
end

function omegaterm_completes_as_program --argument-names name
    test -z "$omegaterm_draws_list"
    and command -q -- $name
end

function omegaterm_add_names
    set -q omegaterm_taken_names
    or set -g omegaterm_taken_names (builtin --names) (functions --names --all)
    set -l new_names
    for name in $argv
        contains -- $name $omegaterm_taken_names; and continue
        omegaterm_completes_as_program $name; and continue
        function $name --description omegaterm
        end
        set -a new_names $name
    end
    set -ga omegaterm_added_names $new_names
    omegaterm_is_elsewhere; and omegaterm_forget_completions $argv
    omegaterm_colour_typed_names_again $new_names
end

function omegaterm_forget_completions
    set -l commands -c$argv
    complete --erase $commands
    complete --no-files $commands
end

function omegaterm_colour_typed_names_again
    for word in (commandline | string split -n ' ')
        contains -- $word $argv; or continue
        commandline -i ' '
        commandline -f backward-delete-char
        return
    end
end

function omegaterm_remove_name --argument-names name
    set -l position (contains --index -- $name $omegaterm_added_names)
    or return
    functions -e -- $name
    set -e omegaterm_added_names[$position]
end

function omegaterm_follow_folder --argument-names folder
    omegaterm_is_elsewhere; and return
    set -g omegaterm_is_told_folder
    cd $folder 2>/dev/null
    set -e omegaterm_is_told_folder
end

function omegaterm_show_prompt --argument-names folder prompt
    omegaterm_follow_folder $folder
    set -g omegaterm_prompt $prompt
    commandline -f repaint
end

function omegaterm_folder_changed --on-variable PWD
    set -q omegaterm_is_told_folder; or omegaterm_is_elsewhere
    or omegaterm_tell folder $PWD
end

function omegaterm_edit --argument-names text cursor
    commandline -r -- $text
    commandline -C -- $cursor
end

function omegaterm_follow_message
    set -l message $argv
    switch $message[1]
        case prompt
            omegaterm_show_prompt $message[2] $message[3]
        case edit
            omegaterm_edit $message[2] $message[3]
        case insert
            commandline -i -- $message[2]
        case remember
            history append -- $message[2]
        case names
            source $omegaterm_folder/names.fish 2>/dev/null
            commandline -f repaint
        case merge
            history merge
    end
end

function omegaterm_read_message
    set -l message (string split0 <$omegaterm_folder/message)
    if test "$message[1]" != "$omegaterm_last_message"
        set -g omegaterm_last_message $message[1]
        omegaterm_follow_message $message[2..]
    end
    omegaterm_tell received $message[1]
end

function omegaterm_announce_start --on-event fish_prompt
    functions -e omegaterm_announce_start
    omegaterm_tell started
end

function omegaterm_bind_list_keys --argument-names mode
    if test -n "$omegaterm_draws_list"
        bind -M $mode tab omegaterm_ask_for_completions
        return
    end
    bind -M $mode tab omegaterm_before_list complete omegaterm_after_list
    bind -M $mode ctrl-r omegaterm_forget_list history-pager
end

for mode in default insert
    bind -M $mode enter expand-abbr omegaterm_submit
    bind -M $mode ctrl-j expand-abbr omegaterm_submit
    bind -M $mode ctrl-d omegaterm_leave
    bind -M $mode ctrl-l omegaterm_clear
    omegaterm_bind_list_keys $mode
end

for mode in default insert replace replace_one visual
    bind -M $mode ctrl-alt-shift-f12 omegaterm_read_message
end

source $omegaterm_folder/colours.fish

if omegaterm_is_elsewhere
    set -g fish_color_valid_path
end

if test -n "$omegaterm_draws_list"
    set -g fish_complete_path
end

if test -f "$omegaterm_own_bindings"
    source $omegaterm_own_bindings
end
