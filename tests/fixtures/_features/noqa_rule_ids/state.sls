/tmp/a:
  file.managed:
    - source: salt://{{ a}}/x  # noqa: 206
    - user: {{ b}}  # noqa 206
    - group: {{ c}}  # noqa: 204 206
    - contents: {{ d}}  # noqa: 204
