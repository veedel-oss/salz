{% import_yaml './defaults.yaml' as defaults %}
{{ defaults.network }}:
  docker_network.present: []
