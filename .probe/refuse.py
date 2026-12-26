p='crates/ardia-ui/src/primitives/text_input.rs'; s=open(p).read()
a="let copied = cx.write_to_clipboard(ClipboardItem::new_string(selected));"; assert s.count(a)==1
s=s.replace(a,'let copied = !std::env::var_os("ARDIA_REFUSE_GATE").is_some_and(|gate| std::path::Path::new(&gate).exists()) && cx.write_to_clipboard(ClipboardItem::new_string(selected));')
open(p,'w').write(s)
