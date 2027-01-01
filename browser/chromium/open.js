const ru=navigator.language.startsWith('ru');
const [action,query]=location.hash.slice(1).split('?');
const url=new URLSearchParams(query).get('url');
if (['play','queue','later'].includes(action) && /^https?:\/\//i.test(url)) {
  document.querySelector('p').textContent=ru ? 'Браузер не видит локальный мост. Откройте ссылку через установленное приложение Lumina.' : 'The browser cannot reach the native host. Send the link through the installed Lumina application.';
  const link=document.querySelector('a');
  link.href=`lumina://${action}?${query}`;
  link.textContent=({play:ru?'Смотреть в Lumina':'Play in Lumina',queue:ru?'Добавить в очередь':'Add to queue',later:ru?'Смотреть позже':'Watch later'})[action];
}
