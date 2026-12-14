__virtualname__ = "pkg"


def __virtual__():
    return __virtualname__


def installed(name):
    return {}


def _helper():
    pass


def list_(name):
    return {}


__func_alias__ = {"list_": "list"}
