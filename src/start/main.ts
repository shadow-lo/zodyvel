import { mount } from 'svelte';
import '../styles/base.css';
import './start.css';
import Start from './Start.svelte';
import './pixel-start.css';

mount(Start, { target: document.getElementById('app')! });
