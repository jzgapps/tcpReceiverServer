fn main() {
    #[cfg(target_os = "windows")]
    {
        embed_resource::compile("tcp_receiver_server.rc", None::<&str>);
    }
}
