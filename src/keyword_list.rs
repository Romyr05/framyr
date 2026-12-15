use crate::token_types::TokenType;

// maps a word to its keyword TokenType, or Identifier if it isn't a keyword
pub fn keywords_lookup(word: &str) -> TokenType {
    match word {
        "let" => TokenType::Initialize,
        "const" => TokenType::Const,
        "function" => TokenType::Function,
        "return" => TokenType::Return,
        "render" => TokenType::Render,
        "script" => TokenType::Script,
        "style" => TokenType::Style,
        "stylesheet" => TokenType::Stylesheet,
        "if" => TokenType::If,
        "else" => TokenType::Else,
        "while" => TokenType::While,
        "for" => TokenType::For,
        "in" => TokenType::In,
        "button" => TokenType::Button,
        "box" => TokenType::Box,
        "text" => TokenType::Text,
        "image" => TokenType::Image,
        "form" => TokenType::Form,
        "div" => TokenType::Div,
        "par" => TokenType::Paragraph,
        "input" => TokenType::Input,
        "checkbox" => TokenType::Checkbox,
        "radio" => TokenType::Radio,
        "slider" => TokenType::Slider,
        "dropdown" => TokenType::Dropdown,
        "icon" => TokenType::Icon,
        "list" => TokenType::List,
        "grid" => TokenType::Grid,
        "row" => TokenType::Row,
        "column" => TokenType::Column,
        "option" => TokenType::Option,
        "item" => TokenType::Item,
        "fragment" => TokenType::Fragment,
        // literals
        "true" | "false" => TokenType::Boolean,
        "null" => TokenType::Null,
        // logic operators
        "and" => TokenType::LogicAnd,
        "or" => TokenType::LogicOr,
        "not" => TokenType::Not,
        // attributes
        "id" => TokenType::IdName,
        "class" => TokenType::ClassName,
        //styling
        "align" => TokenType::StyleAlign,
        "padding" => TokenType::StylePad,
        "margin" => TokenType::StyleMargin,
        "height" => TokenType::StyleHeight,
        "width" => TokenType::StyleWidth,
        "color" => TokenType::StyleColor,
        "border" => TokenType::StyleBorder,
        // events
        "on_click" => TokenType::OnClick,
        // linked files
        "src" => TokenType::Src,
        _ => TokenType::Identifier,
    }
}

pub fn is_element_keyword(token_type: TokenType) -> bool {
    matches!(
        token_type,
        TokenType::Button
            | TokenType::Box
            | TokenType::Text
            | TokenType::Image
            | TokenType::Form
            | TokenType::Div
            | TokenType::Paragraph
            | TokenType::Input
            | TokenType::Checkbox
            | TokenType::Radio
            | TokenType::Slider
            | TokenType::Dropdown
            | TokenType::Icon
            | TokenType::List
            | TokenType::Grid
            | TokenType::Row
            | TokenType::Column
            | TokenType::Option
            | TokenType::Item
            | TokenType::Fragment
            | TokenType::Script
            | TokenType::Style
            | TokenType::Stylesheet
    )
}

// Script and CSS blocks hold source text, not HTML: their bodies stay raw and
// only `src` is meaningful on them.
pub fn is_raw_text_element(token_type: TokenType) -> bool {
    matches!(
        token_type,
        TokenType::Script | TokenType::Style | TokenType::Stylesheet
    )
}

// Elements whose text is CSS and therefore goes into <head>.
pub fn is_css_element(token_type: TokenType) -> bool {
    matches!(token_type, TokenType::Style | TokenType::Stylesheet)
}

pub fn is_event_name(name: &str) -> bool {
    matches!(
        name,
        "on_click" | "on_hover" | "on_focus" | "on_blur" | "on_change" | "on_submit"
    )
}

pub fn is_attribute_keyword(token_type: TokenType) -> bool {
    matches!(
        token_type,
        TokenType::IdName
            | TokenType::ClassName
            | TokenType::StyleAlign
            | TokenType::StylePad
            | TokenType::StyleMargin
            | TokenType::StyleHeight
            | TokenType::StyleWidth
            | TokenType::StyleColor
            | TokenType::StyleBorder
            | TokenType::OnClick
            | TokenType::Src
    )
}

pub fn element_name(token_type: TokenType) -> &'static str {
    match token_type {
        TokenType::Button => "button",
        TokenType::Box => "box",
        TokenType::Text => "text",
        TokenType::Image => "image",
        TokenType::Form => "form",
        TokenType::Div => "div",
        TokenType::Paragraph => "par",
        TokenType::Input => "input",
        TokenType::Checkbox => "checkbox",
        TokenType::Radio => "radio",
        TokenType::Slider => "slider",
        TokenType::Dropdown => "dropdown",
        TokenType::Icon => "icon",
        TokenType::List => "list",
        TokenType::Grid => "grid",
        TokenType::Row => "row",
        TokenType::Column => "column",
        TokenType::Option => "option",
        TokenType::Item => "item",
        TokenType::Fragment => "fragment",
        TokenType::Script => "script",
        TokenType::Style => "style",
        TokenType::Stylesheet => "stylesheet",
        _ => "?element",
    }
}

pub fn attribute_name(token_type: TokenType) -> &'static str {
    match token_type {
        TokenType::IdName => "id",
        TokenType::ClassName => "class",
        TokenType::StyleAlign => "align",
        TokenType::StylePad => "padding",
        TokenType::StyleMargin => "margin",
        TokenType::StyleHeight => "height",
        TokenType::StyleWidth => "width",
        TokenType::StyleColor => "color",
        TokenType::StyleBorder => "border",
        TokenType::OnClick => "on_click",
        TokenType::Src => "src",
        _ => "?attr",
    }
}

// Maps a DSL event attribute to the HTML event-handler attribute it emits.
pub fn event_html_name(name: &str) -> &'static str {
    match name {
        "on_click" => "onclick",
        "on_hover" => "onmouseenter",
        "on_focus" => "onfocus",
        "on_blur" => "onblur",
        "on_change" => "onchange",
        "on_submit" => "onsubmit",
        _ => "?event",
    }
}
