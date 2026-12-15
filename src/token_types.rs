use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenType {
    LeftParen,
    RightParen,
    LeftBrace,
    RightBrace,
    LeftBracket,
    RightBracket,
    Comma,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    PlusEqual,
    MinusEqual,
    StarEqual,
    SlashEqual,
    Equal,
    Equality,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    LogicAnd,
    LogicOr,
    Not,
    Dot,
    Colon,
    Caret,
    Number,
    Float,
    String,
    Boolean,
    Null,
    Word,
    Identifier,
    Initialize,
    Const,
    Function,
    Return,
    Render,
    Script,
    Style,
    Stylesheet,
    If,
    Else,
    While,
    For,
    In,
    Button,
    Box,
    Text,
    Image,
    Form,
    Div,
    Paragraph,
    Input,
    Checkbox,
    Radio,
    Slider,
    Dropdown,
    Icon,
    List,
    Grid,
    Row,
    Column,
    Option,
    Item,
    Fragment,
    IdName,
    ClassName,
    StyleAlign,
    StylePad,
    StyleMargin,
    StyleHeight,
    StyleWidth,
    StyleColor,
    StyleBorder,
    OnClick,
    Src,
    Newline,
    Eof,
}

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct Token<'a> {
    pub token_type: TokenType,
    pub lexeme: &'a str,
    pub line: usize,
}

impl<'a> Token<'a> {
    pub fn new(token_type: TokenType, lexeme: &'a str, line: usize) -> Self {
        Token {
            token_type,
            lexeme,
            line,
        }
    }
}

impl Token<'_> {
    // The same operator token, with its text taken from a fixed string
    // instead of the source. Operators are the only tokens the AST keeps, so
    // this lets the AST outlive the source text it was parsed from.
    pub fn to_static_operator(self) -> Token<'static> {
        let lexeme = match self.token_type {
            TokenType::Plus => "+",
            TokenType::Minus => "-",
            TokenType::Star => "*",
            TokenType::Slash => "/",
            TokenType::Percent => "%",
            TokenType::Caret => "^",
            TokenType::Equality => "==",
            TokenType::NotEqual => "!=",
            TokenType::Less => "<",
            TokenType::LessEqual => "<=",
            TokenType::Greater => ">",
            TokenType::GreaterEqual => ">=",
            TokenType::LogicAnd => "and",
            TokenType::LogicOr => "or",
            TokenType::Not => "not",
            other => unreachable!("{:?} is not an operator", other),
        };
        Token::new(self.token_type, lexeme, self.line)
    }
}

impl fmt::Display for Token<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}({:?})", self.token_type, self.lexeme)
    }
}
