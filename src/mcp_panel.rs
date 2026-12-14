use gpui_kit::component::dock::{BasePanel, Panel, PanelEvent};
use gpui_kit::{prelude::*, *};
pub(crate) struct McpPanel {
    pub assistant: Entity<crate::assistant_panel::AssistantPanel>,
    pub focus: FocusHandle,
}
impl EventEmitter<PanelEvent> for McpPanel {}
impl Focusable for McpPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
impl BasePanel for McpPanel {
    fn panel_name(&self) -> &'static str {
        "PdMcp"
    }
    fn visible(&self, _: &App) -> bool {
        crate::mcp_panel_available()
    }
    fn closable(&self, _: &App) -> bool {
        false
    }
}
impl Panel for McpPanel {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        "MCP"
    }
}
impl Render for McpPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let panel = self.assistant.read(cx);
        let endpoint = panel.endpoint().unwrap_or_else(|| "Not connected".into());
        let (waiting, answered, cancelled) = panel.request_counts();
        div()
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .child("MCP connection")
            .child(endpoint)
            .child(format!(
                "Requests: {waiting} waiting, {answered} answered, {cancelled} cancelled"
            ))
            .child("Chat, tours and assistance controls are in the Assistant tab.")
    }
}
