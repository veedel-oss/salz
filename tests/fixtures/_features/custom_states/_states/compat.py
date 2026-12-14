__virtualname__ = "docker_container"


def running(name):
    return {"name": name, "result": True, "changes": {}, "comment": ""}
