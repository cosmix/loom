use serde_json::Value;
use tungstenite::Message;

use super::support::{bootstrap, connect_ws, host, project, read_until, serve, skip};

#[test]
#[serial_test::parallel]
fn test_refuse_binary_frame_in_solo_mode() {
    if skip("test_refuse_binary_frame_in_solo_mode") {
        return;
    }
    let project = project();
    let server = serve(&project);
    let cookies = bootstrap(&server);
    let origin = format!("http://{}", host(&server));
    let mut socket = connect_ws(&server, &cookies, Some(&origin)).expect("admitted socket");
    read_until(&mut socket, "hello");
    socket
        .send(Message::binary(vec![0, 1, 0]))
        .expect("send binary frame");
    // Both frames should be refused in order. If binary is dropped, the text refusal arrives first.
    socket.send(Message::text("{")).expect("send invalid JSON");
    let frame = read_until(&mut socket, "refused");
    drop(socket);
    server.stop().expect("stop");

    let refused: Value = serde_json::from_str(&frame).expect("refusal JSON");
    assert_eq!(refused["command"], "frame");
    assert_eq!(refused["reason"], "binary frames are not accepted");
}
