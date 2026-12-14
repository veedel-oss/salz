web:
  docker_container.running:
    - image: nginx

my-vpc:
  boto_vpc.present: []
