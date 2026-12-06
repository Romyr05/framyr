// Static descriptions of the built-in components. Keeping the HTML mapping,
// body rule, and accepted attributes in one table means the parser, generator,
// and diagnostics cannot drift apart as components are added.
use crate::keyword_list::is_raw_text_element;
use crate::token_types::TokenType;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyPolicy {
    Required,
    Optional,
    Forbidden,
}

#[derive(Clone, Copy)]
pub struct ComponentSpec {
    pub tag: &'static str,
    pub void_tag: bool,
    pub body: BodyPolicy,
    pub common_attributes: bool,
    pub options: &'static [&'static str],
    pub events: &'static [&'static str],
    pub default_style: &'static str,
    pub fixed_attributes: &'static [(&'static str, &'static str)],
}

// Attributes every ordinary element accepts. Component-specific options are
// listed on the individual spec.
pub const COMMON_ATTRIBUTES: &[&str] = &[
    "id", "class", "align", "padding", "margin", "height", "width", "color", "border",
];

// Hover and click work on anything with a tag. Focus and blur only fire on
// focusable elements, so they are limited to buttons and form controls.
const POINTER_EVENTS: &[&str] = &["on_click", "on_hover"];
const FOCUS_EVENTS: &[&str] = &["on_click", "on_hover", "on_focus", "on_blur"];
const FORM_EVENTS: &[&str] = &["on_click", "on_hover", "on_focus", "on_blur", "on_change"];
// `submit` is fired on the form itself, never on its controls.
const FORM_ELEMENT_EVENTS: &[&str] = &["on_click", "on_hover", "on_submit"];

static DIV: ComponentSpec = ComponentSpec {
    tag: "div",
    void_tag: false,
    body: BodyPolicy::Required,
    common_attributes: true,
    options: &[],
    events: POINTER_EVENTS,
    default_style: "",
    fixed_attributes: &[],
};

static TEXT: ComponentSpec = ComponentSpec { tag: "h1", ..DIV };

static PAR: ComponentSpec = ComponentSpec { tag: "p", ..DIV };

static BUTTON: ComponentSpec = ComponentSpec {
    tag: "button",
    events: FOCUS_EVENTS,
    ..DIV
};

// A form is the only element that accepts on_submit; the browser fires submit
// on the form and bubbles it outward, not into the controls inside it.
static FORM: ComponentSpec = ComponentSpec {
    tag: "form",
    events: FORM_ELEMENT_EVENTS,
    ..DIV
};

// A box is a normal div with a visible border by default. A user border
// attribute is written later and therefore wins over this default.
static BOX: ComponentSpec = ComponentSpec {
    tag: "div",
    default_style: "border:1px solid;",
    ..DIV
};

static INPUT: ComponentSpec = ComponentSpec {
    tag: "input",
    void_tag: true,
    body: BodyPolicy::Forbidden,
    common_attributes: true,
    options: &[
        "type",
        "value",
        "placeholder",
        "name",
        "disabled",
        "required",
        "readonly",
    ],
    events: FORM_EVENTS,
    default_style: "",
    fixed_attributes: &[],
};

static CHECKBOX: ComponentSpec = ComponentSpec {
    tag: "input",
    void_tag: true,
    body: BodyPolicy::Forbidden,
    common_attributes: true,
    options: &["value", "name", "checked", "disabled"],
    events: FORM_EVENTS,
    default_style: "",
    fixed_attributes: &[("type", "checkbox")],
};

static RADIO: ComponentSpec = ComponentSpec {
    fixed_attributes: &[("type", "radio")],
    ..CHECKBOX
};

static SLIDER: ComponentSpec = ComponentSpec {
    options: &["value", "name", "min", "max", "step", "disabled"],
    fixed_attributes: &[("type", "range")],
    ..CHECKBOX
};

static DROPDOWN: ComponentSpec = ComponentSpec {
    tag: "select",
    void_tag: false,
    body: BodyPolicy::Required,
    common_attributes: true,
    options: &["name", "multiple", "disabled", "required"],
    events: FORM_EVENTS,
    default_style: "",
    fixed_attributes: &[],
};

static OPTION: ComponentSpec = ComponentSpec {
    tag: "option",
    void_tag: false,
    body: BodyPolicy::Required,
    common_attributes: true,
    options: &["value", "selected", "disabled"],
    events: POINTER_EVENTS,
    default_style: "",
    fixed_attributes: &[],
};

static ICON: ComponentSpec = ComponentSpec {
    tag: "span",
    void_tag: false,
    body: BodyPolicy::Optional,
    common_attributes: true,
    options: &["name", "label"],
    events: POINTER_EVENTS,
    default_style: "",
    fixed_attributes: &[],
};

// An image is a void tag. `src` is an ordinary HTML attribute here, unlike the
// raw-text elements where it inlines a file.
static IMAGE: ComponentSpec = ComponentSpec {
    tag: "img",
    void_tag: true,
    body: BodyPolicy::Forbidden,
    common_attributes: true,
    options: &["src", "alt"],
    events: POINTER_EVENTS,
    default_style: "",
    fixed_attributes: &[],
};

static LIST: ComponentSpec = ComponentSpec {
    tag: "ul",
    default_style: "overflow-y:auto;",
    ..DIV
};

static ITEM: ComponentSpec = ComponentSpec { tag: "li", ..DIV };

static GRID: ComponentSpec = ComponentSpec {
    tag: "div",
    default_style: "display:grid;",
    options: &["columns", "rows", "gap"],
    ..DIV
};

static ROW: ComponentSpec = ComponentSpec {
    tag: "div",
    default_style: "display:flex;flex-direction:row;",
    options: &["gap"],
    ..DIV
};

static COLUMN: ComponentSpec = ComponentSpec {
    tag: "div",
    default_style: "display:flex;flex-direction:column;",
    options: &["gap"],
    ..DIV
};

pub fn spec(kind: TokenType) -> Option<&'static ComponentSpec> {
    match kind {
        TokenType::Div => Some(&DIV),
        TokenType::Text => Some(&TEXT),
        TokenType::Paragraph => Some(&PAR),
        TokenType::Button => Some(&BUTTON),
        TokenType::Box => Some(&BOX),
        TokenType::Input => Some(&INPUT),
        TokenType::Checkbox => Some(&CHECKBOX),
        TokenType::Radio => Some(&RADIO),
        TokenType::Slider => Some(&SLIDER),
        TokenType::Dropdown => Some(&DROPDOWN),
        TokenType::Option => Some(&OPTION),
        TokenType::Icon => Some(&ICON),
        TokenType::Image => Some(&IMAGE),
        TokenType::Form => Some(&FORM),
        TokenType::List => Some(&LIST),
        TokenType::Item => Some(&ITEM),
        TokenType::Grid => Some(&GRID),
        TokenType::Row => Some(&ROW),
        TokenType::Column => Some(&COLUMN),
        _ => None,
    }
}

// Return the canonical, static spelling of an attribute name when this
// component accepts it. Contextual option names come from the source, so they
// are matched against the spec's static lists before they reach the AST.
pub fn resolve_attribute(kind: TokenType, name: &str) -> Option<&'static str> {
    if is_raw_text_element(kind) {
        return (name == "src").then_some("src");
    }
    let spec = spec(kind)?;
    if spec.common_attributes
        && let Some(&attribute) = COMMON_ATTRIBUTES
            .iter()
            .find(|&&attribute| attribute == name)
    {
        return Some(attribute);
    }
    if let Some(&attribute) = spec.options.iter().find(|&&attribute| attribute == name) {
        return Some(attribute);
    }
    if let Some(&attribute) = spec.events.iter().find(|&&attribute| attribute == name) {
        return Some(attribute);
    }
    None
}

pub fn body_policy(kind: TokenType) -> BodyPolicy {
    spec(kind)
        .map(|spec| spec.body)
        .unwrap_or(BodyPolicy::Required)
}
