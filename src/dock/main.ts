import { mount } from 'svelte';
import '../styles/base.css';
import Dock from './Dock.svelte';

mount(Dock, { target: document.getElementById('app')! });
