import { createApp } from 'vue'
import App from './App.vue'
import './style.css'

// 生产环境屏蔽浏览器行为：右键菜单、调试快捷键
if (!import.meta.env.DEV) {
  window.addEventListener('contextmenu', (e) => e.preventDefault())
  window.addEventListener('keydown', (e) => {
    const key = e.key.toUpperCase()
    if (e.key === 'F12' || (e.ctrlKey && e.shiftKey && ['I', 'J', 'C'].includes(key))) {
      e.preventDefault()
    }
  })
}

createApp(App).mount('#app')
