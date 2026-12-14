from salt.utils.decorators.jinja import jinja_filter, jinja_global, jinja_test


@jinja_filter("to_bool")
def to_bool(val):
    return val


@jinja_filter()
def unique(values):
    return values


@jinja_test("match")
def test_match(txt, rgx):
    return False


@jinja_global("raise")
def raise_error(msg):
    raise Exception(msg)
