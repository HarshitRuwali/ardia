const FIRST_INSTANCE_TRIES: usize = 3;

pub(crate) fn claim_first_instance<T>(
    mut create: impl FnMut() -> std::io::Result<T>,
    mut exists: impl FnMut() -> bool,
) -> std::io::Result<T> {
    let mut refused = None;
    for _ in 0..FIRST_INSTANCE_TRIES {
        match create() {
            Ok(made) => return Ok(made),
            Err(problem) if problem.kind() == std::io::ErrorKind::PermissionDenied => {
                if exists() {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::AddrInUse,
                        "another Ardia is serving this control pipe",
                    ));
                }
                refused = Some(problem);
            }
            Err(problem) => return Err(problem),
        }
    }
    Err(refused.unwrap_or_else(|| std::io::Error::other("the control pipe couldn't be created")))
}
