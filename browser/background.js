// No page listeners: access the current tab only after a menu or toolbar click.
const api = globalThis.browser ?? chrome;
const ru = api.i18n.getUILanguage().startsWith('ru');
const host = 'io.github.xronni.lumina';
const entries = [
  ['play', 'Play in Lumina', 'Смотреть в Lumina'],
  ['queue', 'Add to Lumina queue', 'В очередь Lumina'],
  ['later', 'Watch later in Lumina', 'Смотреть позже в Lumina'],
];
api.runtime.onInstalled.addListener(() => {
  for (const [id,en,rus] of entries) {
    api.contextMenus.create({id, title:ru ? rus : en, contexts:['link','video','page'], documentUrlPatterns:['https://*/*','http://*/*']});
  }
});
function currentVideo(pause, expected) {
  if (location.href !== expected) return null;
  const videos = [...document.querySelectorAll('video')];
  const video = videos.find(v=>!v.paused && !v.ended) ?? videos[0];
  if (!video || !Number.isFinite(video.duration)) return null;
  if (pause) video.pause();
  return video.currentTime;
}
async function send(action, tab, info={}) {
  if (!tab?.id) return;
  const tabId=tab.id;
  try {
    const page=info.pageUrl ?? tab.url;
    const link=info.linkUrl || page;
    if (!/^https?:\/\//i.test(link)) throw new Error('Unsupported address');
    const useVideo=action==='play' && link===page;
    const inspect = async pause => {
      try {
        const [r] = await api.scripting.executeScript({target:{tabId},func:currentVideo,args:[pause,page]});
        return r?.result ?? null;
      } catch {return null;}
    };
    const start=useVideo ? await inspect(false) : null;
    let response;
    try { response=await api.runtime.sendNativeMessage(host,{action,url:link,start}); }
    catch {
      // Sandboxed browser packages may not expose Native Messaging hosts.
      const params=new URLSearchParams({url:link});
      if (start!==null) params.set('start',String(start));
      await api.tabs.create({url:api.runtime.getURL('open.html')+'#'+action+'?'+params});
      return;
    }
    if (!response?.ok) throw new Error('Lumina did not accept the URL');
    if (start!==null) await inspect(true);
    await api.action.setTitle({tabId,title:'Lumina'});
    await api.action.setBadgeText({tabId,text:'✓'});
    setTimeout(()=>api.action.setBadgeText({tabId,text:''}).catch(()=>{}),1800);
  } catch (error) {
    console.warn('Lumina:',error.message);
    await api.action.setBadgeText({tabId,text:'!'});
    await api.action.setTitle({tabId,title:ru?'Не удалось передать ссылку. Проверьте установку моста Lumina.':'Cannot send link. Check the Lumina native host installation.'});
  }
}
api.contextMenus.onClicked.addListener((info,tab)=>send(String(info.menuItemId),tab,info));
api.action.onClicked.addListener(tab=>send('play',tab));
