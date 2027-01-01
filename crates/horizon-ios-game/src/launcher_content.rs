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
#[derive(Debug, Clone)]
struct LauncherShader { file: String, key: String }
fn installed_shaders(home:&Path)->Result<Vec<LauncherShader>,String> {
    let folder=home.join("shaderpacks");
    match fs::symlink_metadata(&folder) { Ok(m) if m.file_type().is_symlink() || !m.is_dir()=>return Err("shaderpacks is not a real folder".into()), Err(e) if e.kind()==io::ErrorKind::NotFound=>return Ok(vec![]), Err(e)=>return Err(e.to_string()), _=>{} }
    let mut paths=Vec::new();
    for item in fs::read_dir(&folder).map_err(|e|e.to_string())? {
        let e=item.map_err(|e|e.to_string())?;
        let Ok(name)=e.file_name().into_string() else {continue};
        let ty=e.file_type().map_err(|e|e.to_string())?;
        if !valid_name(&name) || name.starts_with('.') || name.contains(':') || (!ty.is_dir() && !ty.is_file()) { continue; }
        paths.push((name,e.path(),ty.is_dir(),ty.is_file()));
    }
    // The game's shader picker resolves duplicate manifest identities by filename order.
    paths.sort_by(|a,b|a.0.cmp(&b.0));
    let mut out=Vec::new(); let mut keys=std::collections::HashSet::new();
    for (file,path,is_dir,is_file) in paths {
        let key=if horizon_shader_api::package::is_pack(&path) {
            horizon_shader_api::Pack::read_manifest(&path).map(|m|format!("horizon:{}",m.id)).unwrap_or_else(|_|file.clone())
        } else if (is_file && file.to_ascii_lowercase().ends_with(".zip")) || (is_dir && path.join("shaders").is_dir()) {
            file.clone()
        } else {continue};
        if keys.insert(key.clone()) {out.push(LauncherShader{file,key});}
    }
    out.sort_by_key(|s|s.file.to_lowercase()); Ok(out)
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
fn fps_unlimited(text:&str)->Result<bool,String> {
    let mut value=None;
    for (k,v) in text.lines().filter_map(|line|line.split_once(':')) { if k=="maxFps" {
        if value.is_some() { return Err("duplicate maxFps entries".into()); }
        value=Some(v.trim().parse::<u32>().map_err(|_|"invalid maxFps value")?);
    }}
    Ok(value.unwrap_or(120)>=260)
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
            Ok(serde_json::Value::Array(installed_shaders(home)?.into_iter().map(|shader|{let on=shader.key==chosen || shader.file==chosen;serde_json::json!({"id":shader.file,"enabled":on})}).collect()))},
        "settings"=>{let options=read_optional(&home.join("options.txt")).map_err(|e|e.to_string())?;let graphics=read_optional(&home.join("horizon-graphics.txt")).map_err(|e|e.to_string())?;
            let mut rows=vec![serde_json::json!({"id":"Hiện skin của tôi (trên máy này)","enabled":!home.join("HRZOwnSkinDisabled.enable").is_file()}),serde_json::json!({"id":"FPS Unlock 260 / 60 (bản beta không khuyến khích dùng)","enabled":fps_unlimited(&options)?}),serde_json::json!({"id":"VSync","enabled":settings_value(&options,"enableVsync",true)?}),serde_json::json!({"id":"FXAA","enabled":settings_value(&graphics,"fxaa",false)?}),serde_json::json!({"id":"Tiết kiệm pin","enabled":settings_value(&graphics,"batteryMode",false)?}),serde_json::json!({"id":"Giảm lag: độ phân giải động (bản beta không khuyến khích dùng)","enabled":settings_value(&graphics,"dynamicResolution",false)?})];
            rows.push(serde_json::json!({"id":"Render FPS thử nghiệm (F3, có thể nóng máy)","enabled":home.join("HRZRenderFPSExperiment.enable").is_file()}));
            if bundle.join("Frameworks/MoltenVK.framework/MoltenVK").is_file() {rows.push(serde_json::json!({"id":"Vulkan / MoltenVK (thử nghiệm)","enabled":home.join("HRZVulkanBeta.enable").is_file()}));}
            #[cfg(feature="java-fabric-experimental")]
            rows.push(serde_json::json!({"id":"Fabric Java (thử nghiệm, có thể lỗi)","enabled":home.join("HRZFabricExperimental.enable").is_file()}));
            #[cfg(feature="java-fabric-experimental")]
            rows.push(serde_json::json!({"id":"RAM Java 512 / 256 MiB (bản beta không khuyến khích dùng)","enabled":home.join("HRZJavaHeap512.enable").is_file()}));
            #[cfg(feature="java-fabric-experimental")]
            rows.push(serde_json::json!({"id":"Tắt mod Java nặng (máy RAM thấp)","enabled":home.join("HRZJavaDisableHeavy.enable").is_file()}));
            #[cfg(feature="java-live-bridge-wip")]
            rows.push(serde_json::json!({"id":"Bridge Java vào game (bản beta không khuyến khích dùng)","enabled":home.join("HRZJavaLiveBridge.enable").is_file()}));
            Ok(serde_json::Value::Array(rows))},
        "installed"=>{let mut rows=Vec::new(); for group in ["mods","packs","shaders"] {let serde_json::Value::Array(items)=list(home,bundle,group)? else {unreachable!()}; for mut item in items {item["kind"]=serde_json::json!(group);rows.push(item)}} Ok(serde_json::Value::Array(rows))},
        "mods"=>{let state=read_optional(&home.join("horizon-mods.txt")).map_err(|e|e.to_string())?;
            Ok(serde_json::Value::Array(built_mods(bundle)?.into_iter().map(|(id,version)|{let on=mod_is_enabled(&state,&id);serde_json::json!({"id":id,"version":version,"enabled":on})}).collect()))},
        #[cfg(feature="java-mod-diagnostics")]
        "java-mods"=>{
            let folder=crate::java_diagnostics::prepare_mod_folder(home).map_err(|e|e.to_string())?;
            let inventory=crate::java_mod_manager::list(&folder).map_err(|e|e.to_string())?;
            // Per-mod preflight/boot rows from the last scan (logs/java-mods-status.json),
            // written by the bridge log at app start and around every boot attempt.
            let recorded=crate::java_bridge_log::read_rows(home);
            let mut rows=Vec::new();
            #[cfg(feature="java-fabric-experimental")]
            rows.push(serde_json::json!({"id":crate::java_fabric_launch::status(),"kind":"java-warning"}));
            // Mission constraint, stated on this screen: cheat-style modules (Meteor and
            // alike) are for single-player worlds and the user's own server only — never
            // public servers — and nothing here bypasses any server's anti-cheat.
            rows.push(serde_json::json!({"id":"Mod kiểu gian lận (như Meteor): chỉ dùng ở thế giới đơn hoặc server của riêng bạn — không dùng trên server công cộng; Horizon không né cơ chế chống gian lận của server nào.", "kind":"java-warning"}));
            if inventory.truncated { rows.push(serde_json::json!({"id":"Danh sách giới hạn 512 JAR", "kind":"java-warning"})); }
            // The 0b measure of the last run: the share of the mods' calls that go
            // through Horizon's own code, and the methods still the game's own code.
            if let Some(measure)=crate::java_bridge_log::read_measure(home) {
                let percent=measure.get("horizonPercent").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let calls=measure.get("calls").and_then(|v| v.as_u64()).unwrap_or(0);
                let distinct=measure.get("distinct").and_then(|v| v.as_u64()).unwrap_or(0);
                let pending=measure.get("queue").and_then(|v| v.as_array()).map(|q| q.len()).unwrap_or(0);
                rows.push(serde_json::json!({"id":format!("Lần chạy gần nhất: {percent:.1}% lời gọi của mod đi qua code của Horizon ({calls} lời gọi, {distinct} hàm). Còn {pending} hàm là code của game."), "kind":"java-warning"}));
            }
            let heavy_enabled: Vec<String>=inventory.entries.iter()
                .filter(|e| e.state==crate::java_mod_manager::ModState::EnabledFile)
                .filter_map(|e| recorded.get(&e.name))
                .filter(|row| row.get("heavy").and_then(|v| v.as_bool()).unwrap_or(false))
                .map(|row| row.get("name").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map(str::to_string)
                    .or_else(|| row.get("id").and_then(|v| v.as_str()).map(str::to_string))
                    .unwrap_or_default())
                .collect();
            if !heavy_enabled.is_empty() {
                rows.push(serde_json::json!({"id":format!("Mod nặng với máy RAM thấp: {}. Cân nhắc tắt (hoặc bật \"Tắt mod Java nặng\" trong Cài đặt).", heavy_enabled.join(", ")), "kind":"java-warning"}));
            }
            for entry in inventory.entries {
                let conflict=entry.state==crate::java_mod_manager::ModState::Conflict;
                let enabled=entry.state==crate::java_mod_manager::ModState::EnabledFile;
                let rec=recorded.get(&entry.name);
                let text=|key:&str| rec.and_then(|r| r.get(key)).and_then(|v| v.as_str()).unwrap_or_default().to_string();
                let loaded=rec.and_then(|r| r.get("loaded")).and_then(|v| v.as_bool()).unwrap_or(false);
                let state=text("state");
                let mut label=entry.name.clone();
                let (mod_id,version,name)=(text("id"),text("version"),text("name"));
                if !mod_id.is_empty() {
                    label=format!("{} ({mod_id}{})", if name.is_empty() { entry.name.clone() } else { name }, if version.is_empty() { String::new() } else { format!(" {version}") });
                }
                rows.push(serde_json::json!({"id":entry.name,"kind":"java-mods","enabled":enabled,"conflict":conflict,"loaded":loaded,"label":label,"state":state,"reason":text("reason"),"heavy":rec.and_then(|r| r.get("heavy")).and_then(|v| v.as_bool()).unwrap_or(false)}));
            }
            Ok(serde_json::Value::Array(rows))
        },
        _=>Err("unknown category".into())
    }
}
fn toggle(home:&Path,bundle:&Path,kind:&str,id:&str,on:bool)->Result<(),String> {
    match kind {
        "packs"=>{if !valid_name(id) || !installed_packs(home)?.iter().any(|n|n==id){return Err("Không tìm thấy resource pack".into())}
            let path=home.join("options.txt");let text=read_optional(&path).map_err(|e|e.to_string())?;let mut packs=packs_from_options(&text)?;let key=format!("file/{id}");packs.retain(|x|x!=&key);if on {packs.push(key)}
            let data=update_option(&text,"resourcePacks",&serde_json::to_string(&packs).map_err(|e|e.to_string())?)?;atomic_write(&path,&data).map_err(|e|e.to_string())},
        "shaders"=>{if !valid_name(id) {return Err("Tên shader không hợp lệ".into())} let shaders=installed_shaders(home)?; let shader=shaders.iter().find(|shader|shader.file==id).ok_or("Không tìm thấy shader")?;
            let path=home.join("horizon-graphics.txt");let text=read_optional(&path).map_err(|e|e.to_string())?;let current=shader_choice(&text)?;let choice=if on {shader.key.as_str()} else if current==shader.key || current==id {""} else {return Ok(())};
            let data=update_option(&text,"pickedShaderPack",choice)?;let data=update_option(&data,"shaders","off")?;atomic_write(&path,&data).map_err(|e|e.to_string())},
        "settings"=>{
            #[cfg(feature="java-live-bridge-wip")]
            if id=="Bridge Java vào game (bản beta không khuyến khích dùng)" {
                let marker=home.join("HRZJavaLiveBridge.enable");
                if on {return atomic_write(&marker,"experimental\n").map_err(|e|e.to_string());}
                return match fs::remove_file(marker) {Ok(())=>Ok(()),Err(e) if e.kind()==io::ErrorKind::NotFound=>Ok(()),Err(e)=>Err(e.to_string())};
            }
            #[cfg(feature="java-fabric-experimental")]
            if id=="RAM Java 512 / 256 MiB (bản beta không khuyến khích dùng)" {
                let marker=home.join("HRZJavaHeap512.enable");
                if on {return atomic_write(&marker,"512\n").map_err(|e|e.to_string());}
                return match fs::remove_file(marker) {Ok(())=>Ok(()),Err(e) if e.kind()==io::ErrorKind::NotFound=>Ok(()),Err(e)=>Err(e.to_string())};
            }
            #[cfg(feature="java-fabric-experimental")]
            if id=="Fabric Java (thử nghiệm, có thể lỗi)" {
                let marker=home.join("HRZFabricExperimental.enable");
                if on {
                    // Explicit retry after a previous interrupted experimental startup.
                    #[cfg(target_os="ios")]
                    return crate::java_fabric_lock::JARS.edit(|| {
                        crate::java_fabric_recovery::acknowledge(home).map_err(|e|e.to_string())?;
                        atomic_write(&marker,"experimental\n").map_err(|e|e.to_string())
                    });
                    #[cfg(not(target_os="ios"))]
                    return atomic_write(&marker,"experimental\n").map_err(|e|e.to_string());
                }
                return match fs::remove_file(marker) {Ok(())=>Ok(()),Err(e) if e.kind()==io::ErrorKind::NotFound=>Ok(()),Err(e)=>Err(e.to_string())};
            }
            if id=="Vulkan / MoltenVK (thử nghiệm)" {
                let marker=home.join("HRZVulkanBeta.enable");
                if on {
                    if !bundle.join("Frameworks/MoltenVK.framework/MoltenVK").is_file(){return Err("Không có MoltenVK trong app".into())}
                    // Explicit user retry clears a previous incomplete-start marker.
                    match fs::remove_file(home.join("HRZRendererPending.enable")) { Ok(())=>{}, Err(e) if e.kind()==io::ErrorKind::NotFound=>{}, Err(e)=>return Err(e.to_string()) }
                    return atomic_write(&marker,"experimental\n").map_err(|e|e.to_string());
                }
                return match fs::remove_file(marker) {Ok(())=>Ok(()),Err(e) if e.kind()==io::ErrorKind::NotFound=>Ok(()),Err(e)=>Err(e.to_string())};
            }
            if id=="Hiện skin của tôi (trên máy này)" {
                let marker=home.join("HRZOwnSkinDisabled.enable");
                if !on { return atomic_write(&marker,"disabled\n").map_err(|e|e.to_string()); }
                return match fs::remove_file(marker) {Ok(())=>Ok(()),Err(e) if e.kind()==io::ErrorKind::NotFound=>Ok(()),Err(e)=>Err(e.to_string())};
            }
            if id=="Tắt mod Java nặng (máy RAM thấp)" {
                let marker=home.join("HRZJavaDisableHeavy.enable");
                if on { return atomic_write(&marker,"enabled\n").map_err(|e|e.to_string()); }
                return match fs::remove_file(marker) {Ok(())=>Ok(()),Err(e) if e.kind()==io::ErrorKind::NotFound=>Ok(()),Err(e)=>Err(e.to_string())};
            }
            if id=="Render FPS thử nghiệm (F3, có thể nóng máy)" {
                let marker=home.join("HRZRenderFPSExperiment.enable");
                if on { return atomic_write(&marker,"experimental\n").map_err(|e|e.to_string()); }
                return match fs::remove_file(marker) {Ok(())=>Ok(()),Err(e) if e.kind()==io::ErrorKind::NotFound=>Ok(()),Err(e)=>Err(e.to_string())};
            }
            if id=="FPS Unlock 260 / 60 (bản beta không khuyến khích dùng)" { let path=home.join("options.txt");let text=read_optional(&path).map_err(|e|e.to_string())?;let data=update_option(&text,"maxFps",if on {"260"} else {"60"})?;return atomic_write(&path,&data).map_err(|e|e.to_string()); }
            let (file,key)=match id {"VSync"=>("options.txt","enableVsync"),"FXAA"=>("horizon-graphics.txt","fxaa"),"Tiết kiệm pin"=>("horizon-graphics.txt","batteryMode"),"Giảm lag: độ phân giải động (bản beta không khuyến khích dùng)"=>("horizon-graphics.txt","dynamicResolution"),_=>return Err("Cài đặt không hỗ trợ".into())};
            let path=home.join(file);let text=read_optional(&path).map_err(|e|e.to_string())?;let data=update_option(&text,key,if on {"true"} else {"false"})?;atomic_write(&path,&data).map_err(|e|e.to_string())},
        "mods"=>{if !valid_mod(id) || !built_mods(bundle)?.contains_key(id){return Err("Mod không có trong bản app này".into())}
            let path=home.join("horizon-mods.txt");let text=read_optional(&path).map_err(|e|e.to_string())?;let key=format!("mod.{id}");let data=update_option(&text,&key,if on {"true"} else {"false"})?;atomic_write(&path,&data).map_err(|e|e.to_string())},
        #[cfg(feature="java-mod-diagnostics")]
        "java-mods"=>{
            let edit=|| {
                let folder=crate::java_diagnostics::prepare_mod_folder(home).map_err(|e|e.to_string())?;
                crate::java_mod_manager::set_enabled(&folder,id,on)
                    .map_err(|e|format!("Không đổi được JAR: {e}"))
            };
            #[cfg(feature="java-fabric-experimental")]
            { crate::java_fabric_lock::JARS.edit(edit) }
            #[cfg(not(feature="java-fabric-experimental"))]
            { edit() }
        },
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
    /// Synchronous network request: callers must use a background thread.
    #[unsafe(no_mangle)] pub unsafe extern "C" fn hrz_modrinth_install(kind:*const c_char,id:*const c_char,version:*const c_char)->*mut c_char {
        reply(std::panic::catch_unwind(|| {
            let (home, _) = paths()?;
            let kind=match unsafe {input(kind)}? {
                "mod"=>crate::modrinth_catalog::Kind::Mod,
                "shader"=>crate::modrinth_catalog::Kind::Shader,
                "resourcepack"=>crate::modrinth_catalog::Kind::ResourcePack,
                "modpack"=>crate::modrinth_catalog::Kind::Modpack,
                _=>return Err("Loại nội dung không hỗ trợ".into()),
            };
            let id=unsafe {input(id)}?;
            let version=unsafe {input(version)}?;
            let selected=(!version.is_empty()).then_some(version);
            let name=crate::modrinth_install::install(id,kind,selected,|source,dest| {
                #[cfg(feature="java-fabric-experimental")]
                if dest=="java-mods" { return crate::java_fabric_lock::JARS.edit(||crate::launcher_import::import(&home,source,dest)); }
                crate::launcher_import::import(&home,source,dest)
            })?;
            Ok(serde_json::json!({"name":name}))
        }).unwrap_or_else(|_|Err("Không cài được nội dung".into())))
    }
    #[unsafe(no_mangle)] pub unsafe extern "C" fn hrz_content_toggle(kind:*const c_char,id:*const c_char,on:bool)->*mut c_char {
        reply(std::panic::catch_unwind(||{let (h,b)=paths()?;let kind=unsafe{input(kind)}?;let id=unsafe{input(id)}?;if kind=="skins" {skin_toggle(&h,id,on)?} else {toggle(&h,&b,kind,id,on)?};Ok(serde_json::Value::Null)}).unwrap_or_else(|_|Err("launcher error".into())))
    }
    #[unsafe(no_mangle)] pub unsafe extern "C" fn hrz_content_import(kind:*const c_char, source:*const c_char)->*mut c_char {
        reply(std::panic::catch_unwind(|| {
            let (home, _) = paths()?;
            let kind = unsafe {input(kind)}?; let source = unsafe {input(source)}?;
            #[cfg(feature="java-fabric-experimental")]
            let name = if kind == "java-mods" {
                crate::java_fabric_lock::JARS.edit(||crate::launcher_import::import(&home, Path::new(source), kind))?
            } else { crate::launcher_import::import(&home, Path::new(source), kind)? };
            #[cfg(not(feature="java-fabric-experimental"))]
            let name = crate::launcher_import::import(&home, Path::new(source), kind)?;
            Ok(serde_json::json!({"name":name}))
        }).unwrap_or_else(|_|Err("Không nhập được tệp".into())))
    }
    /// Preview a local override, or the current Microsoft profile's public skin texture.
    /// Ely.by and default account skins are not fetched by this preview yet.
    #[unsafe(no_mangle)] pub extern "C" fn hrz_skin_face()->*mut c_char {
        reply(std::panic::catch_unwind(|| {
            let (home, _) = paths()?;
            let key = horizon_client::accounts::player_key();
            let choice = horizon_client::own_skin::SkinChoice::for_profile(&home, key.as_deref());
            let Some(file) = choice.file else {
                let (Some(key), Some((url, slim))) = (key.as_deref(), horizon_client::accounts::player_skin()) else {
                    return Ok(serde_json::json!({"source":"unavailable"}));
                };
                return match crate::account_skin_preview::request(key, &url) {
                    crate::account_skin_preview::Preview::Pending => Ok(serde_json::json!({"source":"account_pending"})),
                    crate::account_skin_preview::Preview::Failed => Ok(serde_json::json!({"source":"account_failed"})),
                    crate::account_skin_preview::Preview::Ready(rgba) => {
                        let pixels = crate::launcher_skin::face_layers(&rgba).ok_or("Không đọc được mặt skin")?;
                        Ok(serde_json::json!({"pixels":pixels,"rgba":rgba,"slim":slim,"cape":null,"source":"microsoft"}))
                    }
                };
            };
            let folder = home.join("skins");
            if !horizon_client::own_skin::list(&folder).iter().any(|name| name == &file) { return Ok(serde_json::Value::Null); }
            let metadata = std::fs::symlink_metadata(folder.join(&file)).map_err(|_| "Skin không đọc được")?;
            if !metadata.file_type().is_file() || metadata.len() > 1024 * 1024 { return Err("Skin không hợp lệ hoặc lớn hơn 1 MiB".into()); }
            use std::io::Read;
            let mut bytes = Vec::new();
            std::fs::File::open(folder.join(&file)).map_err(|_| "Skin không đọc được")?.take(1024 * 1024 + 1).read_to_end(&mut bytes).map_err(|_| "Skin không đọc được")?;
            if bytes.len() > 1024 * 1024 { return Err("Skin lớn hơn 1 MiB".into()); }
            let rgba = horizon_client::own_skin::decode(&bytes)?;
            let pixels = crate::launcher_skin::face_layers(&rgba).ok_or("Không đọc được mặt skin")?;
            // A cape selected in the game's local wardrobe, never an invented account cape.
            let cape = match horizon_client::own_skin::CapeChoice::load(&home, key.as_deref()) {
                Some(horizon_client::own_skin::CapeChoice::Local(id)) if id.len()==64 && id.bytes().all(|b|b.is_ascii_hexdigit()) => {
                    let path=home.join("game-wardrobe").join("images").join(format!("{id}.png"));
                    let mut data=Vec::new();
                    let read=std::fs::File::open(path).and_then(|f| f.take(1024*1024+1).read_to_end(&mut data));
                    if read.is_ok() && data.len()<=1024*1024 && data.len()>=24 && &data[..8]==b"\x89PNG\r\n\x1a\n" {
                        let w=u32::from_be_bytes(data[16..20].try_into().unwrap());
                        let h=u32::from_be_bytes(data[20..24].try_into().unwrap());
                        if (w,h)==(64,32) || (w,h)==(22,17) {
                            horizon_client::hud::decode_bytes(&data).ok().and_then(|(w,h,data)|horizon_client::skins::process_cape(w,h,&data))
                        } else { None }
                    } else { None }
                }
                _ => None,
            };
            Ok(serde_json::json!({"pixels":pixels,"rgba":rgba,"slim":choice.slim,"cape":cape,"source":"local"}))
        }).unwrap_or_else(|_|Err("skin preview unavailable".into())))
    }
    // These calls expose only account status and device-code instructions, never tokens.
    #[unsafe(no_mangle)] pub extern "C" fn hrz_account_status()->*mut c_char {
        let value=std::panic::catch_unwind(|| {
            use horizon_client::accounts::State;
            let (status, name, code, link, provider, error) = match horizon_client::accounts::state() {
                State::Offline => ("offline", None, None, None, None, None),
                State::OfflineProfile(name) => ("offline_profile", Some(name), None, None, Some("offline"), None),
                State::Resuming => ("resuming", None, None, None, None, None),
                State::Starting => ("starting", None, None, None, None, None),
                State::Progress(_) => ("progress", None, None, None, None, None),
                State::Code { code, link } => ("code", None, Some(code), Some(link), Some("microsoft"), None),
                State::SignedIn(account) => { let provider = if account.key().starts_with("ely") { "ely" } else { "microsoft" }; ("signed_in", Some(account.name), None, None, Some(provider), None) },
                State::Failed(error) => ("failed", None, None, None, None, Some(crate::launcher_account::safe_error(&error))),
            };
            let has_profile = horizon_client::accounts::profiles().player().is_some();
            Ok(serde_json::json!({"status":status,"busy":crate::launcher_account::busy(status),"name":name,"code":code,"link":link,"provider":provider,"error":error,"has_profile":has_profile}))
        }).unwrap_or_else(|_|Err("account state unavailable".into()));
        reply(value)
    }
    /// Saved profile names and local keys only: never tokens or secret-store contents.
    #[unsafe(no_mangle)] pub extern "C" fn hrz_account_profiles()->*mut c_char {
        reply(std::panic::catch_unwind(|| {
            let profiles = horizon_client::accounts::profiles();
            let selected = profiles.player().map(|p| p.key());
            let entries: Vec<_> = profiles.players().into_iter().map(|p| {
                let key = p.key();
                let provider = if key.starts_with("offline:") { "offline" } else if key.starts_with("ely") { "ely" } else { "microsoft" };
                serde_json::json!({"key":key,"name":p.name(),"provider":provider,"selected":selected.as_deref()==Some(key.as_str())})
            }).collect();
            Ok(serde_json::json!(entries))
        }).unwrap_or_else(|_|Err("profiles unavailable".into())))
    }
    #[unsafe(no_mangle)] pub unsafe extern "C" fn hrz_account_select(key:*const c_char)->bool {
        std::panic::catch_unwind(|| {
            let Ok(key) = (unsafe {input(key)}) else { return false; };
            if !horizon_client::accounts::profiles().players().iter().any(|p| p.key()==key) { return false; }
            horizon_client::accounts::select(key.to_owned()); true
        }).unwrap_or(false)
    }
    /// Removes only the selected profile after the user confirms in UIKit.
    #[unsafe(no_mangle)] pub extern "C" fn hrz_account_signout()->bool {
        std::panic::catch_unwind(|| horizon_client::accounts::sign_out().is_ok()).unwrap_or(false)
    }
    #[unsafe(no_mangle)] pub extern "C" fn hrz_account_microsoft() { let _=std::panic::catch_unwind(horizon_client::accounts::sign_in); }
    /// Credentials are sent only to the existing Ely login routine, never in status JSON or logs.
    #[unsafe(no_mangle)] pub unsafe extern "C" fn hrz_account_ely(username:*const c_char, password:*const c_char, otp:*const c_char)->bool {
        std::panic::catch_unwind(|| {
            let (Ok(username), Ok(password), Ok(otp)) = (unsafe {input(username)}, unsafe {input(password)}, unsafe {input(otp)}) else { return false; };
            let (username, otp) = (username.trim(), otp.trim());
            if !crate::launcher_account::valid_ely(username, password, otp) { return false; }
            horizon_client::accounts::sign_in_ely(username.to_owned(), password.to_owned(), otp.to_owned()); true
        }).unwrap_or(false)
    }
    #[unsafe(no_mangle)] pub extern "C" fn hrz_account_cancel() { let _=std::panic::catch_unwind(horizon_client::accounts::cancel); }
    #[unsafe(no_mangle)] pub unsafe extern "C" fn hrz_account_offline(name:*const c_char)->bool {
        std::panic::catch_unwind(|| {
            let Ok(name)= (unsafe {input(name)}) else { return false; };
            let name=name.trim();
            if !crate::launcher_account::valid_offline_name(name) { return false; }
            horizon_client::accounts::add_offline(name.to_owned()); true
        }).unwrap_or(false)
    }
    #[unsafe(no_mangle)] pub unsafe extern "C" fn hrz_content_free(p:*mut c_char){if !p.is_null(){drop(unsafe{CString::from_raw(p)})}}
}

#[cfg(all(test, feature = "java-fabric-experimental"))]
mod fabric_gate_tests {
    use super::*;
    #[test]
    fn fabric_opt_in_is_off_until_user_enables_it() {
        let home = std::env::temp_dir().join(format!("hrz-launcher-fabric-optin-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(&home).unwrap();
        let id = "Fabric Java (thử nghiệm, có thể lỗi)";
        let find = || list(&home, &home, "settings").unwrap().as_array().unwrap().iter().find(|row| row["id"] == id).unwrap()["enabled"].as_bool().unwrap();
        assert!(!find());
        toggle(&home, &home, "settings", id, true).unwrap();
        assert!(find());
        assert!(home.join("HRZFabricExperimental.enable").is_file());
        toggle(&home, &home, "settings", id, false).unwrap();
        assert!(!find());
        toggle(&home, &home, "settings", id, false).unwrap();
        fs::remove_dir_all(home).unwrap();
    }
    #[test]
    fn launcher_file_switch_obeys_fabric_gate() {
        let home = std::env::temp_dir().join(format!("hrz-launcher-fabric-gate-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(home.join("mods-java")).unwrap();
        fs::write(home.join("mods-java/test.jar"), b"fixture").unwrap();
        let rows = list(&home, &home, "java-mods").unwrap();
        assert!(rows.as_array().unwrap().iter().any(|v| v["kind"] == "java-warning"));
        assert!(crate::java_fabric_lock::JARS.begin());
        let denied = toggle(&home, &home, "java-mods", "test.jar", false);
        crate::java_fabric_lock::JARS.release();
        assert!(denied.is_err());
        assert!(home.join("mods-java/test.jar").is_file());
        toggle(&home, &home, "java-mods", "test.jar", false).unwrap();
        assert!(home.join("mods-java/test.jar.disabled").is_file());
        fs::remove_dir_all(home).unwrap();
    }
}

#[cfg(test)]
mod render_bench_switch_tests {
    use super::*;
    #[test]
    fn opt_in_does_not_change_game_fps_or_vsync() {
        let home = std::env::temp_dir().join(format!("hrz-render-bench-switch-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(&home).unwrap();
        let options = "maxFps:60\nenableVsync:true\n";
        fs::write(home.join("options.txt"), options).unwrap();
        let id = "Render FPS thử nghiệm (F3, có thể nóng máy)";
        let enabled = || list(&home, &home, "settings").unwrap().as_array().unwrap().iter()
            .find(|row| row["id"] == id).unwrap()["enabled"].as_bool().unwrap();
        assert!(!enabled());
        toggle(&home, &home, "settings", id, true).unwrap();
        assert!(enabled());
        assert_eq!(fs::read_to_string(home.join("options.txt")).unwrap(), options);
        toggle(&home, &home, "settings", id, false).unwrap();
        assert!(!enabled());
        assert_eq!(fs::read_to_string(home.join("options.txt")).unwrap(), options);
        fs::remove_dir_all(home).unwrap();
    }
}
