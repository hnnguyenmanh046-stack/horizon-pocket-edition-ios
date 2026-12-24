//! Launcher switches: only already-built mods and local resource packs, applied on next Play.
use std::{collections::BTreeMap, fs, io, path::{Path, PathBuf}};

fn read_optional(path: &Path) -> io::Result<String> {
    match fs::read_to_string(path) { Ok(s) => Ok(s), Err(e) if e.kind()==io::ErrorKind::NotFound => Ok(String::new()), Err(e) => Err(e) }
}
fn atomic_write(path: &Path, data: &str) -> io::Result<()> {
    use std::io::Write;
    let parent=path.parent().ok_or_else(||io::Error::other("no parent directory"))?;
    fs::create_dir_all(parent)?;
    let tmp=parent.join(format!(".hrz-switch-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()));
    let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
    let result=(||{ f.write_all(data.as_bytes())?; f.sync_all()?; fs::rename(&tmp,path) })();
    if result.is_err() { let _=fs::remove_file(tmp); } result
}
fn valid_mod(id: &str)->bool { !id.is_empty() && id.len()<=128 && id.bytes().all(|c|c.is_ascii_alphanumeric() || c==b'_' || c==b'-') }
fn valid_name(s:&str)->bool { !s.is_empty() && s.len()<=255 && s!="." && s!=".." && !s.contains(['/', '\\', '\n', '\r', '\0']) }
fn packs_from_options(text:&str)->Result<Vec<String>,String> {
    let mut found=None;
    for line in text.lines() { if let Some(value)=line.strip_prefix("resourcePacks:") { if found.is_some(){ return Err("options.txt has duplicate resourcePacks entries".into()) } found=Some(serde_json::from_str::<Vec<String>>(value.trim()).map_err(|e|e.to_string())?); } }
    Ok(found.unwrap_or_default())
}
fn update_option(text:&str,key:&str,value:&str)->Result<String,String> {
    let mut out=String::new(); let mut found=false;
    for line in text.lines() {
        if line.split_once(':').is_some_and(|(k,_)|k==key) { if found {return Err(format!("duplicate {key} entries"))} found=true; out.push_str(key);out.push(':');out.push_str(value); }
        else { out.push_str(line); } out.push('\n');
    }
    if !found {out.push_str(key);out.push(':');out.push_str(value);out.push('\n');} Ok(out)
}
fn installed_packs(home:&Path)->Result<Vec<String>,String> {
    let folder=home.join("resourcepacks");
    match fs::symlink_metadata(&folder) { Ok(m) if m.file_type().is_symlink() || !m.is_dir()=>return Err("resourcepacks is not a real folder".into()), Err(e) if e.kind()==io::ErrorKind::NotFound=>return Ok(vec![]), Err(e)=>return Err(e.to_string()), _=>{} }
    let mut names=Vec::new();
    for e in fs::read_dir(folder).map_err(|e|e.to_string())? { let e=e.map_err(|e|e.to_string())?; let Ok(name)=e.file_name().into_string() else {continue}; let ty=e.file_type().map_err(|e|e.to_string())?;
        if valid_name(&name) && (ty.is_dir() || (ty.is_file() && name.to_ascii_lowercase().ends_with(".zip"))) {names.push(name)}
    }
    names.sort_by_key(|s|s.to_lowercase()); Ok(names)
}
fn installed_shaders(home:&Path)->Result<Vec<String>,String> {
    let folder=home.join("shaderpacks");
    match fs::symlink_metadata(&folder) { Ok(m) if m.file_type().is_symlink() || !m.is_dir()=>return Err("shaderpacks is not a real folder".into()), Err(e) if e.kind()==io::ErrorKind::NotFound=>return Ok(vec![]), Err(e)=>return Err(e.to_string()), _=>{} }
    let mut out=Vec::new(); for item in fs::read_dir(folder).map_err(|e|e.to_string())? {let e=item.map_err(|e|e.to_string())?; let Ok(name)=e.file_name().into_string() else {continue}; let ty=e.file_type().map_err(|e|e.to_string())?;let lower=name.to_ascii_lowercase();
        if valid_name(&name) && !name.contains(':') && (ty.is_dir() || (ty.is_file() && (lower.ends_with(".zip") || lower.ends_with(".hshader")))) {out.push(name)}
    } out.sort_by_key(|s|s.to_lowercase());Ok(out)
}
fn shader_choice(text:&str)->Result<String,String> {
    let mut picked=None; let mut legacy=None;
    for line in text.lines() {if let Some((k,v))=line.split_once(':') {if k=="pickedShaderPack" {if picked.is_some(){return Err("duplicate shader selection".into())} picked=Some(v.trim().to_owned());} else if k=="shaders" {legacy=Some(v.trim().to_owned());}}}
    let value=picked.filter(|v|!v.is_empty()).or(legacy.filter(|v|v!="off"));Ok(value.unwrap_or_default())
}
fn settings_value(text:&str,key:&str,default:bool)->Result<bool,String> {
    let mut result=None; for (k,v) in text.lines().filter_map(|line|line.split_once(':')) {if k==key {if result.is_some(){return Err(format!("duplicate {key} entries"))};result=Some(match v.trim(){"true"=>true,"false"=>false,_=>return Err(format!("invalid {key} value"))});}}
    Ok(result.unwrap_or(default))
}
fn built_mods(bundle:&Path)->Result<BTreeMap<String,String>,String> {
    let mut mods=BTreeMap::new(); let mut found=false;
    for name in ["native-mods.json","catalog-mods.json","built-older-mods.json"] {
        let path=bundle.join(name); if !path.exists(){continue} found=true;
        let value:serde_json::Value=serde_json::from_str(&read_optional(&path).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
        let rows=value.get("mods").and_then(|x|x.as_array()).ok_or_else(||format!("{name}: missing mods array"))?;
        for row in rows { if let Some(id)=row.get("id").and_then(|x|x.as_str()).filter(|s|valid_mod(s)) {mods.insert(id.to_owned(),row.get("version").and_then(|x|x.as_str()).unwrap_or("").to_owned());} }
    }
    if !found{return Err("Không tìm thấy danh sách mod đã tích hợp trong app".into())} Ok(mods)
}
fn mod_is_enabled(text:&str,id:&str)->bool {
    let key=format!("mod.{id}"); !text.lines().filter_map(|l|l.split_once(':')).filter(|(k,_)|k.trim()==key).any(|(_,v)|v.trim()=="false")
}
fn list(home:&Path,bundle:&Path,kind:&str)->Result<serde_json::Value,String> {
    match kind {
        "packs"=>{let enabled=packs_from_options(&read_optional(&home.join("options.txt")).map_err(|e|e.to_string())?)?;
            Ok(serde_json::Value::Array(installed_packs(home)?.into_iter().map(|name|{let on=enabled.contains(&format!("file/{name}"));serde_json::json!({"id":name,"enabled":on})}).collect()))},
        "shaders"=>{let text=read_optional(&home.join("horizon-graphics.txt")).map_err(|e|e.to_string())?;let chosen=shader_choice(&text)?;
            Ok(serde_json::Value::Array(installed_shaders(home)?.into_iter().map(|id|{let on=id==chosen;serde_json::json!({"id":id,"enabled":on})}).collect()))},
        "settings"=>{let options=read_optional(&home.join("options.txt")).map_err(|e|e.to_string())?;let graphics=read_optional(&home.join("horizon-graphics.txt")).map_err(|e|e.to_string())?;
            Ok(serde_json::json!([{"id":"VSync","enabled":settings_value(&options,"enableVsync",true)?},{"id":"FXAA","enabled":settings_value(&graphics,"fxaa",false)?},{"id":"Tiết kiệm pin","enabled":settings_value(&graphics,"batteryMode",false)?}]))},
        "installed"=>{let mut rows=Vec::new(); for group in ["mods","packs","shaders"] {let serde_json::Value::Array(items)=list(home,bundle,group)? else {unreachable!()}; for mut item in items {item["kind"]=serde_json::json!(group);rows.push(item)}} Ok(serde_json::Value::Array(rows))},
        "mods"=>{let state=read_optional(&home.join("horizon-mods.txt")).map_err(|e|e.to_string())?;
            Ok(serde_json::Value::Array(built_mods(bundle)?.into_iter().map(|(id,version)|{let on=mod_is_enabled(&state,&id);serde_json::json!({"id":id,"version":version,"enabled":on})}).collect()))},
        _=>Err("unknown category".into())
    }
}
fn toggle(home:&Path,bundle:&Path,kind:&str,id:&str,on:bool)->Result<(),String> {
    match kind {
        "packs"=>{if !valid_name(id) || !installed_packs(home)?.iter().any(|n|n==id){return Err("Không tìm thấy resource pack".into())}
            let path=home.join("options.txt");let text=read_optional(&path).map_err(|e|e.to_string())?;let mut packs=packs_from_options(&text)?;let key=format!("file/{id}");packs.retain(|x|x!=&key);if on {packs.push(key)}
            let data=update_option(&text,"resourcePacks",&serde_json::to_string(&packs).map_err(|e|e.to_string())?)?;atomic_write(&path,&data).map_err(|e|e.to_string())},
        "shaders"=>{if !valid_name(id) || !installed_shaders(home)?.iter().any(|n|n==id){return Err("Không tìm thấy shader".into())}
            let path=home.join("horizon-graphics.txt");let text=read_optional(&path).map_err(|e|e.to_string())?;let current=shader_choice(&text)?;let choice=if on {id} else if current==id {""} else {return Ok(())};
            let data=update_option(&text,"pickedShaderPack",choice)?;let data=update_option(&data,"shaders","off")?;atomic_write(&path,&data).map_err(|e|e.to_string())},
        "settings"=>{let (file,key)=match id {"VSync"=>("options.txt","enableVsync"),"FXAA"=>("horizon-graphics.txt","fxaa"),"Tiết kiệm pin"=>("horizon-graphics.txt","batteryMode"),_=>return Err("Cài đặt không hỗ trợ".into())};
            let path=home.join(file);let text=read_optional(&path).map_err(|e|e.to_string())?;let data=update_option(&text,key,if on {"true"} else {"false"})?;atomic_write(&path,&data).map_err(|e|e.to_string())},
        "mods"=>{if !valid_mod(id) || !built_mods(bundle)?.contains_key(id){return Err("Mod không có trong bản app này".into())}
            let path=home.join("horizon-mods.txt");let text=read_optional(&path).map_err(|e|e.to_string())?;let key=format!("mod.{id}");let data=update_option(&text,&key,if on {"true"} else {"false"})?;atomic_write(&path,&data).map_err(|e|e.to_string())},
        _=>Err("unknown category".into())
    }
}

#[cfg(target_os="ios")]
mod ffi {
    use super::*; use std::ffi::{CStr,CString,c_char};
    fn paths()->Result<(PathBuf,PathBuf),String> {
        if std::env::var_os("HRZ_LOBBY_CUSTOM_PATH").is_some(){return Err("Đường dẫn game tùy chỉnh: hãy quản lý trong game".into())}
        let home=std::env::var_os("HRZ_LOBBY_GAME_HOME").map(PathBuf::from).ok_or("missing game home")?;
        let bundle=std::env::current_exe().map_err(|e|e.to_string())?.parent().ok_or("missing app bundle")?.to_owned(); Ok((home,bundle))
    }
    fn skin_list(home:&Path)->Result<serde_json::Value,String> {
        let key=horizon_client::accounts::player_key();
        let choice=horizon_client::own_skin::SkinChoice::for_profile(home,key.as_deref());
        let mut rows=vec![serde_json::json!({"id":"Mặc định","enabled":choice.file.is_none()})];
        for id in horizon_client::own_skin::list(&home.join("skins")) {let selected=choice.file.as_deref()==Some(id.as_str());rows.push(serde_json::json!({"id":id,"enabled":selected}));}
        Ok(serde_json::Value::Array(rows))
    }
    fn skin_toggle(home:&Path,id:&str,on:bool)->Result<(),String> {
        let key=horizon_client::accounts::player_key();let mut choice=horizon_client::own_skin::SkinChoice::for_profile(home,key.as_deref());
        if id=="Mặc định" {if !on{return Ok(())} choice.file=None;} else {
            if !horizon_client::own_skin::list(&home.join("skins")).iter().any(|x|x==id){return Err("Không tìm thấy skin PNG hợp lệ".into())}
            horizon_client::own_skin::load(&home.join("skins"),id)?;
            if on {choice.file=Some(id.to_owned())} else if choice.file.as_deref()==Some(id) {choice.file=None} else {return Ok(())}
        }
        let profiles=home.join("horizon-skins.json");
        if key.is_some() && profiles.exists() {let data=std::fs::read(&profiles).map_err(|e|e.to_string())?;if data.len()>256*1024{return Err("Tệp hồ sơ skin quá lớn".into())}let v:serde_json::Value=serde_json::from_slice(&data).map_err(|e|e.to_string())?;if !v.is_object(){return Err("Tệp hồ sơ skin không hợp lệ".into())}}
        choice.save_for_profile(home,key.as_deref()).map_err(|e|e.to_string())
    }
    fn reply(result:Result<serde_json::Value,String>)->*mut c_char {
        let v=match result {Ok(data)=>serde_json::json!({"ok":true,"data":data}),Err(error)=>serde_json::json!({"ok":false,"error":error})};
        CString::new(v.to_string()).expect("JSON has no raw NUL").into_raw()
    }
    unsafe fn input<'a>(p:*const c_char)->Result<&'a str,String> {if p.is_null(){return Err("missing argument".into())} unsafe{CStr::from_ptr(p)}.to_str().map_err(|e|e.to_string())}
    #[unsafe(no_mangle)] pub unsafe extern "C" fn hrz_content_list(kind:*const c_char)->*mut c_char {
        reply(std::panic::catch_unwind(||{let (h,b)=paths()?;let kind=unsafe{input(kind)}?;if kind=="skins" {skin_list(&h)} else {list(&h,&b,kind)}}).unwrap_or_else(|_|Err("launcher error".into())))
    }
    #[unsafe(no_mangle)] pub unsafe extern "C" fn hrz_content_toggle(kind:*const c_char,id:*const c_char,on:bool)->*mut c_char {
        reply(std::panic::catch_unwind(||{let (h,b)=paths()?;let kind=unsafe{input(kind)}?;let id=unsafe{input(id)}?;if kind=="skins" {skin_toggle(&h,id,on)?} else {toggle(&h,&b,kind,id,on)?};Ok(serde_json::Value::Null)}).unwrap_or_else(|_|Err("launcher error".into())))
    }
    #[unsafe(no_mangle)] pub unsafe extern "C" fn hrz_content_free(p:*mut c_char){if !p.is_null(){drop(unsafe{CString::from_raw(p)})}}
}
