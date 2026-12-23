"""Safe expression language for the 76 built-in gate checks.

Grammar (no arbitrary Python eval):
  ternary  := or ('?' expr ':' ternary)?
  or       := and ('||' and)*
  and      := eq ('&&' eq)*
  eq       := rel (('=='|'!=') rel)*
  rel      := add (('>'|'>='|'<'|'<='|'in') add)*
  add      := mul (('+'|'-') mul)*
  mul      := unary (('*'|'/') unary)*
  unary    := ('!'|'-') unary | postfix
  postfix  := primary ('.' IDENT ('(' args ')')?)*
  primary  := literal | IDENT ('(' args ')')? | '(' expr ')' | '[' args ']'
"""
from __future__ import annotations

from typing import Any

class ExprError(Exception):
    pass


# --------------------------------------------------------------------------- #
# lexer
# --------------------------------------------------------------------------- #
def tokenize(source: str) -> list[tuple[str, Any]]:
    tokens: list[tuple[str, Any]] = []
    i = 0
    n = len(source)
    while i < n:
        ch = source[i]
        if ch.isspace():
            i += 1
            continue
        two = source[i : i + 2]
        if two in ("&&", "||", "==", "!=", ">=", "<="):
            tokens.append((two, two))
            i += 2
            continue
        if ch in "?:!()[],+-*/<>.":
            tokens.append((ch, ch))
            i += 1
            continue
        if ch in ("'", '"'):
            quote = ch
            i += 1
            buf = []
            while i < n and source[i] != quote:
                if source[i] == "\\" and i + 1 < n:
                    buf.append(source[i + 1])
                    i += 2
                else:
                    buf.append(source[i])
                    i += 1
            if i >= n:
                raise ExprError("unterminated string literal")
            i += 1
            tokens.append(("string", "".join(buf)))
            continue
        if ch.isdigit():
            j = i
            while j < n and (source[j].isdigit() or source[j] == "."):
                j += 1
            raw = source[i:j]
            try:
                val = float(raw) if "." in raw else int(raw)
            except ValueError as exc:
                raise ExprError(f"bad number {raw!r}") from exc
            tokens.append(("number", val))
            i = j
            continue
        if ch.isalpha() or ch == "_":
            j = i
            while j < n and (source[j].isalnum() or source[j] in "_./-"):
                # do not swallow a trailing dot that starts a method chain
                if source[j] == "." and (j + 1 >= n or not (source[j + 1].isalnum() or source[j + 1] == "_")):
                    break
                j += 1
            word = source[i:j]
            if word == "true":
                tokens.append(("bool", True))
            elif word == "false":
                tokens.append(("bool", False))
            elif word == "null":
                tokens.append(("null", None))
            elif word == "in":
                tokens.append(("in", "in"))
            else:
                tokens.append(("ident", word))
            i = j
            continue
        raise ExprError(f"unexpected character {ch!r} in {source!r}")
    tokens.append(("eof", None))
    return tokens


# --------------------------------------------------------------------------- #
# parser
# --------------------------------------------------------------------------- #
class Parser:
    def __init__(self, tokens: list[tuple[str, Any]]):
        self.tokens = tokens
        self.pos = 0

    def peek(self) -> tuple[str, Any]:
        return self.tokens[self.pos]

    def take(self, kind: str | None = None):
        token = self.tokens[self.pos]
        if kind is not None and token[0] != kind:
            raise ExprError(f"expected {kind}, got {token[0]}")
        self.pos += 1
        return token

    def parse(self):
        node = self.expr()
        if self.peek()[0] != "eof":
            raise ExprError(f"unexpected trailing token {self.peek()}")
        return node

    def expr(self):
        cond = self.or_expr()
        if self.peek()[0] == "?":
            self.take("?")
            a = self.expr()
            self.take(":")
            b = self.expr()
            return ("ternary", cond, a, b)
        return cond

    def or_expr(self):
        node = self.and_expr()
        while self.peek()[0] == "||":
            self.take()
            node = ("or", node, self.and_expr())
        return node

    def and_expr(self):
        node = self.eq_expr()
        while self.peek()[0] == "&&":
            self.take()
            node = ("and", node, self.eq_expr())
        return node

    def eq_expr(self):
        node = self.rel_expr()
        while self.peek()[0] in ("==", "!="):
            op = self.take()[0]
            node = ("bin", op, node, self.rel_expr())
        return node

    def rel_expr(self):
        node = self.add_expr()
        while self.peek()[0] in (">", ">=", "<", "<=", "in"):
            op = self.take()[0]
            node = ("bin", op, node, self.add_expr())
        return node

    def add_expr(self):
        node = self.mul_expr()
        while self.peek()[0] in ("+", "-"):
            op = self.take()[0]
            node = ("bin", op, node, self.mul_expr())
        return node

    def mul_expr(self):
        node = self.unary()
        while self.peek()[0] in ("*", "/"):
            op = self.take()[0]
            node = ("bin", op, node, self.unary())
        return node

    def unary(self):
        if self.peek()[0] in ("!", "-"):
            op = self.take()[0]
            return ("unary", op, self.unary())
        return self.postfix()

    def postfix(self):
        node = self.primary()
        while self.peek()[0] == ".":
            self.take(".")
            name = self.take("ident")[1]
            if self.peek()[0] == "(":
                self.take("(")
                args = self.arg_list(")")
                node = ("method", node, name, args)
            else:
                node = ("member", node, name)
        return node

    def arg_list(self, closer: str):
        args = []
        if self.peek()[0] == closer:
            self.take(closer)
            return args
        while True:
            args.append(self.expr())
            if self.peek()[0] == ",":
                self.take(",")
                continue
            self.take(closer)
            return args

    def primary(self):
        kind, value = self.peek()
        if kind in ("string", "number", "bool", "null"):
            self.take()
            return ("lit", value)
        if kind == "ident":
            self.take()
            if "." in value and self.peek()[0] == "(":
                # ``clauses.where(...)`` / ``incident.reviewers.none(...)``
                base, method = value.rsplit(".", 1)
                self.take("(")
                args = self.arg_list(")")
                return ("method", ("ident", base), method, args)
            if self.peek()[0] == "(":
                self.take("(")
                args = self.arg_list(")")
                return ("call", value, args)
            return ("ident", value)
        if kind == "(":
            self.take("(")
            node = self.expr()
            self.take(")")
            return node
        if kind == "[":
            self.take("[")
            args = self.arg_list("]")
            return ("list", args)
        raise ExprError(f"unexpected token {kind!r} ({value!r})")


_PARSE_CACHE: dict[str, Any] = {}


def parse(source: str):
    if source in _PARSE_CACHE:
        return _PARSE_CACHE[source]
    node = Parser(tokenize(source)).parse()
    _PARSE_CACHE[source] = node
    return node


# --------------------------------------------------------------------------- #
# helpers
# --------------------------------------------------------------------------- #
def truthy(value: Any) -> bool:
    if isinstance(value, float) and value != value:  # NaN
        return False
    return bool(value)


def _norm(value: Any) -> Any:
    if value is None:
        return ""
    return value


def values_equal(a: Any, b: Any) -> bool:
    a = _norm(a)
    b = _norm(b)
    if isinstance(a, bool) or isinstance(b, bool):
        return isinstance(a, bool) and isinstance(b, bool) and a == b
    if isinstance(a, (int, float)) and isinstance(b, (int, float)):
        return float(a) == float(b)
    return a == b


def _numeric(value: Any) -> float | None:
    if isinstance(value, bool) or value is None or value == "":
        return None
    if isinstance(value, (int, float)):
        return float(value)
    if isinstance(value, str):
        try:
            return float(value.strip())
        except ValueError:
            return None
    return None


def compare(op: str, a: Any, b: Any):
    if op == "==":
        return values_equal(a, b)
    if op == "!=":
        return not values_equal(a, b)
    if op == "in":
        if isinstance(b, (list, tuple, set)):
            return any(values_equal(a, x) for x in b)
        if isinstance(b, str) and isinstance(a, str):
            return a in b
        return False
    na, nb = _numeric(a), _numeric(b)
    if na is None or nb is None:
        return False
    if op == ">":
        return na > nb
    if op == ">=":
        return na >= nb
    if op == "<":
        return na < nb
    if op == "<=":
        return na <= nb
    raise ExprError(f"unknown operator {op}")


PREDICATE_METHODS = {"every", "any", "where", "none"}


class Predicate:
    """A lazily evaluated predicate expression bound to the calling context."""

    __slots__ = ("node", "ctx")

    def __init__(self, node, ctx):
        self.node = node
        self.ctx = ctx

    def __call__(self, element) -> bool:
        return truthy(evaluate_node(self.node, self.ctx.child_ctx(element)))


def evaluate_node(node, ctx) -> Any:
    kind = node[0]
    if kind == "lit":
        return node[1]
    if kind == "ident":
        return ctx.resolve(node[1])
    if kind == "list":
        return [evaluate_node(x, ctx) for x in node[1]]
    if kind == "unary":
        val = evaluate_node(node[2], ctx)
        if node[1] == "!":
            return not truthy(val)
        num = _numeric(val)
        return -num if num is not None else None
    if kind == "and":
        left = evaluate_node(node[1], ctx)
        if not truthy(left):
            return False
        return truthy(evaluate_node(node[2], ctx))
    if kind == "or":
        left = evaluate_node(node[1], ctx)
        if truthy(left):
            return True
        return truthy(evaluate_node(node[2], ctx))
    if kind == "ternary":
        cond = evaluate_node(node[1], ctx)
        return evaluate_node(node[2] if truthy(cond) else node[3], ctx)
    if kind == "bin":
        op = node[1]
        left = evaluate_node(node[2], ctx)
        if op == "&&":  # pragma: no cover - handled in and
            return evaluate_node(node[3], ctx) if truthy(left) else False
        right = evaluate_node(node[3], ctx)
        if op in ("+", "-", "*", "/"):
            na, nb = _numeric(left), _numeric(right)
            if na is None or nb is None:
                return None
            if op == "+":
                return na + nb
            if op == "-":
                return na - nb
            if op == "*":
                return na * nb
            return na / nb if nb else None
        return compare(op, left, right)
    if kind == "member":
        obj = evaluate_node(node[1], ctx)
        return ctx.member(obj, node[2])
    if kind == "call":
        args = [evaluate_node(a, ctx) for a in node[2]]
        return ctx.call(node[1], args)
    if kind == "method":
        obj = evaluate_node(node[1], ctx)
        if node[2] in PREDICATE_METHODS and len(node[3]) == 1:
            args = [Predicate(node[3][0], ctx)]
        else:
            args = [evaluate_node(a, ctx) for a in node[3]]
        return ctx.method(obj, node[2], args)
    raise ExprError(f"bad node {kind!r}")


def evaluate(source: str, ctx) -> Any:
    return evaluate_node(parse(source), ctx)
