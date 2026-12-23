use super::commands::BASH;
use super::live_checks;

live_checks! {
    checks, BASH =>
    starts_in_the_folder,
    runs_a_new_alias,
    changes_folder,
    keeps_quotes_and_comments,
    runs_several_lines,
    runs_a_here_document,
    reports_the_exit_status,
    reports_an_unknown_command,
    prints_accents_and_japanese,
    runs_a_very_long_line,
    stops_with_control_c,
    stops_visible_output_after_50_ms,
    stops_visible_output_after_400_ms,
    stops_visible_output_after_1500_ms,
    stops_hidden_output_after_50_ms,
    stops_hidden_output_after_400_ms,
    stops_hidden_output_after_1500_ms,
    answers_a_question,
    ignores_a_faked_message,
    continues_an_unfinished_command,
    shows_output_before_the_ready_message,
    keeps_text_when_resized_to_60_columns_and_back,
    keeps_keys_typed_while_resized,
    leaves_no_program_behind,
}

live_checks! {
    mac_checks, BASH =>
    runs_an_alias,
    pauses_and_brings_back,
    knows_names_and_variables,
    works_with_strict_shell_options,
    keeps_what_the_last_command_left_behind,
    leaves_the_persons_debug_trap_alone,
    runs_two_commands_as_one,
}
