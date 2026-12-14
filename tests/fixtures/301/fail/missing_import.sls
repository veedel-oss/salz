{% import_yaml './nope.yaml' as settings %}
data:
  docker_volume.present:
    - driver: {{ settings.driver }}
