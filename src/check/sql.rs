//! SQL in metric filters and rule predicates: parsing one SQLite expression (01.3, 01.4, 01.7).

use sqlparser::ast::Expr;
use sqlparser::dialect::SQLiteDialect;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::Token;

/// Parses `text` as exactly one expression in `sqlparser`'s SQLite dialect.
///
/// # Errors
///
/// The parser's message, or a message saying that text follows the expression (for example
/// `a = 1; DROP TABLE x`).
pub(crate) fn parse_expression(text: &str) -> Result<Expr, String> {
    let dialect = SQLiteDialect {};
    let mut parser = Parser::new(&dialect)
        .try_with_sql(text)
        .map_err(|e| e.to_string())?;
    let expr = parser.parse_expr().map_err(|e| e.to_string())?;
    let next = parser.peek_token();
    if next.token != Token::EOF {
        return Err(format!(
            "text after the expression, starting at `{}`",
            next.token
        ));
    }
    Ok(expr)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_expression_parses() {
        assert!(parse_expression("Claim_Close_Date IS NULL").is_ok());
        assert!(parse_expression("a = 1 AND EXISTS (SELECT 1 FROM T t WHERE t.x = a)").is_ok());
    }

    #[test]
    fn anything_else_is_refused() {
        assert!(parse_expression("a = 1; DROP TABLE x").is_err());
        assert!(parse_expression("a = 1 b").is_err());
        assert!(parse_expression("").is_err());
        assert!(parse_expression("a = ").is_err());
    }
}
