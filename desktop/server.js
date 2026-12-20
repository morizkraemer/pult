const input = document.getElementById('url');
input.value = new URLSearchParams(location.search).get('server') ?? '';
input.select();
document.getElementById('f').addEventListener('submit', (e) => { e.preventDefault(); if (input.value.trim()) window.pultDesktop.setServer(input.value.trim()); });
document.getElementById('cancel').addEventListener('click', () => window.close());
