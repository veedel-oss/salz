import salt.utils.functools


def wait(name):
    return {}


def send(name):
    return {}


watch = salt.utils.functools.alias_function(wait, "watch")
fire_master = salt.utils.functools.alias_function(
    send, "fire_master"
)
_hidden = salt.utils.functools.alias_function(send, "_hidden")
not_a_function = len("x")
