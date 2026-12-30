use std::{thread, time::Duration};

use tourbillon::{engine::Engine, pasteboard::PasteboardItem};

fn main() {
    let mut engine = Engine::default();
    engine.start_clipboard_bg_task();

    thread::sleep(Duration::from_millis(100));
    PasteboardItem::Text("Hello".to_string()).write_to_clipboard();
    thread::sleep(Duration::from_millis(100));

    PasteboardItem::Text("World".to_string()).write_to_clipboard();
    thread::sleep(Duration::from_millis(100));

    PasteboardItem::Text("#665643".to_string()).write_to_clipboard();
    thread::sleep(Duration::from_millis(100));

    for item in engine
        .clipboard_history_items
        .lock()
        .expect("Clipboard history is locked")
        .iter()
    {
        dbg!(item);
    }

    engine.set_actions();

    let app_query = "safari";

    let (results, _actions_needs_update) = engine.query_actions(app_query);

    // Using open_action ensures that the ranking stored in the engine is updated
    engine
        .open_action(&results, 0)
        .expect("Couldn't open the action");

    for result in results.results {
        dbg!(result.index_for_action());
    }

    let math_query = "1 + 1 * (2 + 3)";
    dbg!(engine.get_math_result(math_query)).expect("math query failed");

    let conv_query = "1F to C";
    dbg!(engine.get_math_result(conv_query));
}
