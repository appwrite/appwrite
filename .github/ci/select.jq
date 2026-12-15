# Input is e2e.json. $changes contains the filter names matched by paths-filter.
def changed($name): $changes | index($name) != null;

($all or changed("shared")) as $everyService
| [.services[] | select($everyService or changed(.name))] as $services
| (if $extended then ["MariaDB", "PostgreSQL", "MongoDB"] else ["MariaDB"] end) as $databases
| (if $extended or changed("database") then ["dedicated", "shared"] else ["dedicated"] end) as $modes
| {
    server: ($all or changed("server")),
    extension: ($all or changed("rust") or changed("extension")),
    database: ($all or changed("database")),
    modes: $modes,
    services: [
      $services[] as $service
      | $databases[] as $database
      # Cleanup needs the second tenant only in Projects. Leave unrelated suites,
      # grouped jobs and database compatibility jobs at their usual breadth.
      | (if $service.name == "Projects" and changed("projectCleanup") then ["dedicated", "shared"] else $modes end)[] as $mode
      | {service: $service, database: $database, mode: $mode}
    ],
    groups: [.groups[] | select($everyService or any(.services[]; IN($services[].name))) | del(.services)]
  }
| to_entries[]
| "\(.key)=\(.value | tojson)"
