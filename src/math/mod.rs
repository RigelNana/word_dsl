mod ast;
mod latex;
mod symbols;

pub(crate) use ast::{
    FractionKind, MathAlignment, MathAtomKind, MathBarPosition, MathBreakBinary,
    MathBreakBinarySub, MathExpr, MathGroupCharKind, MathLimitLocation, MathNode, MathStyle,
    NaryLimitPlacement,
};
pub(crate) use latex::LatexMathParser;

#[cfg(test)]
mod tests {
    use super::latex::MathParseError;
    use super::*;

    struct MathParserSuite;

    impl MathParserSuite {
        fn parse_ok(input: &str) -> MathExpr {
            LatexMathParser::parse(input)
                .unwrap_or_else(|err| panic!("failed to parse `{input}`: {}", err.message()))
        }

        fn parse_err(input: &str) -> MathParseError {
            LatexMathParser::parse(input)
                .expect_err(&format!("expected parse failure for `{input}`"))
        }
    }

    #[test]
    fn parses_all_thesis_display_equations() {
        let equations = [
            r"\mathrm{IoU} = \frac{|P \cap G|}{|P \cup G|}",
            r"\mathrm{Dice} = \frac{2|P \cap G|}{|P| + |G|}",
            r"I \in \mathbb{R}^{H \times W \times 3}",
            r"M \in \{0, 1\}^{H \times W}",
            r"I_{\mathrm{out}} = F(I, M)",
            r"V > 194, S < 77",
            r"M_f = \max(M_{\mathrm{hfa}}, M_{\mathrm{hsv}})",
            r"I_{\mathrm{out}} = M \odot G(I, M) + (1 - M) \odot I",
            r"R_h = \frac{N_h^{\mathrm{ori}} - N_h^{\mathrm{rep}}}{N_h^{\mathrm{ori}} + \epsilon}",
            r"D_v = \frac{1}{|M|} \sum_{i \in M} \left| V_{\mathrm{rep}}(i) - V_{\mathrm{ori}}(i) \right|",
            r"D_{\mathrm{non}} = \frac{1}{|1 - M|} \sum_{i \in 1 - M} \left| I_{\mathrm{rep}}(i) - I_{\mathrm{ori}}(i) \right|",
            r"T = \frac{\operatorname{Var}(L(I_{\mathrm{rep}}^M))}{\operatorname{Var}(L(I_{\mathrm{ori}}^M)) + \epsilon}",
            r"\Delta E",
            r"76\%",
            r"76%",
        ];
        for eq in equations {
            let expr = MathParserSuite::parse_ok(eq);
            assert!(!expr.is_empty(), "empty AST for `{eq}`");
        }
    }

    #[test]
    fn parses_full_stem_constructs() {
        let constructs = [
            r"\sqrt{x^2 + y^2}",
            r"\sqrt[3]{a + b}",
            r"\binom{n}{k} = \frac{n!}{k!(n-k)!}",
            r"\int_0^{\infty} e^{-x^2} \, dx = \frac{\sqrt{\pi}}{2}",
            r"\sum\limits_{k=1}^{n} k^2 = \frac{n(n+1)(2n+1)}{6}",
            r"\lim_{x \to 0} \frac{\sin x}{x} = 1",
            r"\hat{y}, \bar{x}, \tilde{z}, \vec{v}, \dot{q}, \ddot{q}",
            r"\overline{A \cup B} = \overline{A} \cap \overline{B}",
            r"\underbrace{a + b + \cdots + z}_{26 \text{ terms}} + \overbrace{x + y}^{2}",
            r"\overset{\text{def}}{=} \underset{x \in X}{\arg\min} f(x)",
            r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}",
            r"\begin{bmatrix} 1 & 0 \\ 0 & 1 \end{bmatrix}",
            r"f(x) = \begin{cases} x^2 & x \ge 0 \\ -x & x < 0 \end{cases}",
            r"\begin{aligned} a &= b + c \\ d &= e + f \end{aligned}",
            r"\boxed{E = mc^2}",
            r"f'(x) + f''(x)",
            r"\left\langle u, v \right\rangle \le \|u\| \|v\|",
            r"\left. \frac{df}{dx} \right|_{x=0}",
        ];
        for eq in constructs {
            let expr = MathParserSuite::parse_ok(eq);
            assert!(!expr.is_empty(), "empty AST for `{eq}`");
        }
    }

    #[test]
    fn reports_exact_errors_for_invalid_latex() {
        assert!(
            MathParserSuite::parse_err("   ")
                .message()
                .contains("empty")
        );
        assert!(
            MathParserSuite::parse_err(r"\frac{a}")
                .message()
                .contains("missing")
        );
        assert!(
            MathParserSuite::parse_err(r"\notacommand")
                .message()
                .contains("unknown")
        );
        assert!(
            MathParserSuite::parse_err(r"x_a_b")
                .message()
                .contains("double subscript")
        );
        assert!(
            MathParserSuite::parse_err(r"\left( a + b")
                .message()
                .contains("unclosed")
        );
        assert!(
            MathParserSuite::parse_err(r"\begin{pmatrix} a & b \end{bmatrix}")
                .message()
                .contains("mismatched")
        );
        assert!(
            MathParserSuite::parse_err(r"{a + b")
                .message()
                .contains("unclosed")
        );
    }
}
