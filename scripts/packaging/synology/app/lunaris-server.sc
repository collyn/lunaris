[lunaris_server_web]
title="Lunaris Server (web page, agents)"
desc="Lunaris Server"
port_forward="yes"
dst.ports="8090,8443/tcp"

[lunaris_server_turn]
title="Lunaris Server (TURN relay)"
desc="Lunaris Server"
port_forward="yes"
dst.ports="3478,49160:49260/udp"
