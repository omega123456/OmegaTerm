use super::commands::CMD;
use super::live_checks;
use super::windows_checks::{self, ExpectedCompletion};

live_checks! {
    checks, CMD =>
    starts_in_the_folder,
    runs_a_new_alias,
    changes_folder,
    keeps_quotes_and_comments,
    runs_several_lines,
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
    windows_checks, CMD =>
    claims_no_result,
    completes_a_git_command,
    knows_a_new_alias,
    knows_programs_in_a_changed_path,
    shows_that_an_agent_failed,
}

#[test]
fn lists_completions() {
    windows_checks::lists_completions(
        &CMD,
        &ExpectedCompletion {
            typed: "setl",
            offered: "setlocal",
        },
    );
}

#[test]
fn leaves_out_here_documents() {
    println!("left out: cmd has no here-documents");
}
