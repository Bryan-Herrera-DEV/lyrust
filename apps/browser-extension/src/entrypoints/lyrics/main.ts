import { mount } from 'svelte';
import '../../assets/app.css';
import App from './App.svelte';

const target = document.getElementById('app');
if (target === null) throw new Error('Missing #app root');

export default mount(App, { target });
