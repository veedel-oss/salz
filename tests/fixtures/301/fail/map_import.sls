{% from './map.jinja' import images with context %}
{% for image in images %}
{{ image }}-image:
  docker_image.present:
    - tag: latest
{% endfor %}
